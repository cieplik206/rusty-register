//! A stock authority outside the shop, kept in memory with what it was asked and the faults to come.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use app::payment::gateways::{Exposure, register_exposure};
use app::sales::reservations::{
    self, Authority, AuthorityFuture, Event, Failure, Notice, Part, Purchase, Receipt, Status,
};
use laravel::Application;
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use super::payments::{OnlineTestPackage, TestPaymentsServiceProvider};

/// What happens to the next request instead of an ordinary answer.
#[derive(Clone, Debug)]
pub enum Fault {
    /// Nothing is carried out and nobody answers.
    Down,
    /// The request is carried out and its answer is lost.
    Lost,
    Refuses(&'static str),
}

#[derive(Clone, Debug)]
pub struct Hold {
    pub purchase: Purchase,
    pub receipt: Receipt,
    notices: BTreeMap<String, Notice>,
}

pub struct State {
    pub covers: bool,
    pub stock: BTreeMap<String, u32>,
    pub sets: BTreeMap<u32, Vec<Part>>,
    pub holds: Vec<Hold>,
    pub faults: VecDeque<Fault>,
    /// The requests in order, each as its verb and subject.
    pub calls: Vec<String>,
    pub exposure: Exposure,
    /// No reservation may change, whatever it is told.
    pub frozen: bool,
    /// No purchase is answered, while everything else is.
    pub silent: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            covers: true,
            stock: BTreeMap::new(),
            sets: BTreeMap::new(),
            holds: Vec::new(),
            faults: VecDeque::new(),
            calls: Vec::new(),
            exposure: Exposure::Untouched,
            frozen: false,
            silent: false,
        }
    }
}

impl State {
    fn taken(&self, variant: &str) -> u32 {
        self.holds
            .iter()
            .filter(|hold| matches!(hold.receipt.status, Status::Held | Status::Confirmed))
            .flat_map(|hold| demand(&hold.purchase))
            .filter(|(id, _)| id == variant)
            .map(|(_, qty)| qty)
            .sum()
    }

    fn reserve(&mut self, purchase: &Purchase) -> Result<Receipt, Failure> {
        if self.silent {
            return Err(Failure::Unknown("timeout".into()));
        }
        if let Some(hold) = self.holds.iter().find(|hold| hold.purchase.cart == purchase.cart) {
            return if hold.purchase == *purchase {
                Ok(hold.receipt.clone())
            } else {
                Err(Failure::Refused("cart_conflict".into()))
            };
        }
        let mut wanted = BTreeMap::new();
        for (variant, qty) in demand(purchase) {
            *wanted.entry(variant).or_insert(0) += qty;
        }
        for (variant, qty) in wanted {
            if self.stock.get(&variant).copied().unwrap_or(1000) < self.taken(&variant) + qty {
                return Err(Failure::Refused("insufficient_stock".into()));
            }
        }
        let receipt = Receipt {
            id: laravel::str::uuid().to_string(),
            cart: purchase.cart.clone(),
            status: Status::Held,
            version: 1,
            expires_at: purchase.expires_at.clone(),
            order_id: None,
        };
        self.holds.push(Hold {
            purchase: purchase.clone(),
            receipt: receipt.clone(),
            notices: BTreeMap::new(),
        });
        Ok(receipt)
    }

    fn notify(&mut self, id: &str, notice: &Notice) -> Result<Receipt, Failure> {
        if self.frozen {
            return Err(Failure::Refused("invalid_hold_transition".into()));
        }
        let hold = self
            .holds
            .iter_mut()
            .find(|hold| hold.receipt.id == id)
            .ok_or(Failure::Refused("hold_not_found".into()))?;
        if let Some(known) = hold.notices.get(&notice.reference) {
            return if known == notice {
                Ok(hold.receipt.clone())
            } else {
                Err(Failure::Refused("hold_event_conflict".into()))
            };
        }
        if notice.version != hold.receipt.version {
            return Err(Failure::Refused("stale_hold_version".into()));
        }
        let late = hold.receipt.expires_at.parse::<laravel::time::Timestamp>().unwrap() <= laravel::now().timestamp();
        let status = match (hold.receipt.status, notice.event) {
            (Status::Held, Event::Confirm) if late => return Err(Failure::Refused("payment_after_expiry".into())),
            (Status::Held, Event::Confirm) => Status::Confirmed,
            (Status::Held, Event::Reject | Event::Cancel) | (Status::Confirmed, Event::Cancel) => Status::Released,
            (Status::Held, Event::Expire) if late => Status::Expired,
            _ => return Err(Failure::Refused("invalid_hold_transition".into())),
        };
        hold.receipt.status = status;
        hold.receipt.version += 1;
        if let Some(order) = &notice.order_id {
            hold.receipt.order_id = Some(order.clone());
        }
        hold.notices.insert(notice.reference.clone(), notice.clone());
        Ok(hold.receipt.clone())
    }
}

fn demand(purchase: &Purchase) -> Vec<(String, u32)> {
    purchase
        .lines
        .iter()
        .flat_map(|line| {
            if line.components.is_empty() {
                vec![(line.variant_id.clone(), line.qty)]
            } else {
                line.components
                    .iter()
                    .map(|part| (part.variant_id.clone(), part.qty * line.qty))
                    .collect()
            }
        })
        .collect()
}

#[derive(Clone, Default)]
pub struct Warehouse(Arc<Mutex<State>>);

impl Warehouse {
    /// The warehouse of the running test's application.
    pub fn current() -> Self {
        laravel::config()
            .get::<Self>()
            .expect("the test installs the warehouse")
            .clone()
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn fails(&self, faults: impl IntoIterator<Item = Fault>) {
        self.state().faults.extend(faults);
    }

    pub fn calls(&self) -> Vec<String> {
        self.state().calls.clone()
    }

    pub fn hold(&self, index: usize) -> Hold {
        self.state().holds[index].clone()
    }

    fn answer(
        &self,
        call: String,
        act: impl FnOnce(&mut State) -> Result<Receipt, Failure>,
    ) -> Result<Receipt, Failure> {
        let mut state = self.state();
        state.calls.push(call);
        match state.faults.pop_front() {
            None => act(&mut state),
            Some(Fault::Down) => Err(Failure::Unknown("timeout".into())),
            Some(Fault::Lost) => {
                let _ = act(&mut state);
                Err(Failure::Unknown("timeout".into()))
            }
            Some(Fault::Refuses(code)) => Err(Failure::Refused(code.into())),
        }
    }
}

impl Authority for Warehouse {
    fn name(&self) -> &str {
        "warehouse"
    }

    fn covers<'a>(&'a self, _channel_id: u32) -> AuthorityFuture<'a, laravel::Result<bool>> {
        Box::pin(async { Ok(self.state().covers) })
    }

    fn term(&self) -> Duration {
        Duration::from_secs(900)
    }

    fn sets<'a>(&'a self, products: &'a [u32]) -> AuthorityFuture<'a, laravel::Result<BTreeMap<u32, Vec<Part>>>> {
        Box::pin(async move {
            let sets = self.state().sets.clone();
            Ok(sets.into_iter().filter(|(id, _)| products.contains(id)).collect())
        })
    }

    fn reserve<'a>(&'a self, purchase: &'a Purchase) -> AuthorityFuture<'a, Result<Receipt, Failure>> {
        Box::pin(async move { self.answer(format!("reserve {}", purchase.cart), |state| state.reserve(purchase)) })
    }

    fn find<'a>(&'a self, id: &'a str) -> AuthorityFuture<'a, Result<Receipt, Failure>> {
        Box::pin(async move {
            self.answer("find".into(), |state| {
                let hold = state.holds.iter().find(|hold| hold.receipt.id == id);
                hold.map(|hold| hold.receipt.clone())
                    .ok_or(Failure::Refused("hold_not_found".into()))
            })
        })
    }

    fn find_by_cart<'a>(&'a self, cart: &'a str) -> AuthorityFuture<'a, Result<Receipt, Failure>> {
        Box::pin(async move {
            self.answer("find_by_cart".into(), |state| {
                let hold = state.holds.iter().find(|hold| hold.purchase.cart == cart);
                hold.map(|hold| hold.receipt.clone())
                    .ok_or(Failure::Refused("hold_not_found".into()))
            })
        })
    }

    fn notify<'a>(&'a self, id: &'a str, notice: &'a Notice) -> AuthorityFuture<'a, Result<Receipt, Failure>> {
        Box::pin(async move {
            let event = serde_json::to_value(notice.event).unwrap();
            let call = format!("{} {}", event.as_str().unwrap(), notice.reference);
            self.answer(call, |state| state.notify(id, notice))
        })
    }
}

pub struct WarehousePackage;

impl ServiceProvider for WarehousePackage {
    fn config(&self, config: &mut Config, _env: &Env) {
        config.set(Warehouse::default());
    }

    fn register(&self, app: &mut Registrar) {
        let warehouse = app.config().get::<Warehouse>().unwrap().clone();
        reservations::register(app, Arc::new(warehouse));
        register_exposure(app, "contract_online", |_| {
            Box::pin(async { Ok(Some(Warehouse::current().state().exposure)) })
        });
    }
}

/// An application whose stock belongs to the warehouse.
pub fn app() -> Application {
    app::testing::configure()
        .with_providers(|providers| {
            providers.add(TestPaymentsServiceProvider);
            providers.add(OnlineTestPackage);
            providers.add(WarehousePackage);
        })
        .create()
}
