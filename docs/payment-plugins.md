# Payment methods as plugins

Rusty Register ships no payment method. Every method a cart can pay with comes from a package
registered in `rusty_register::payment::gateways`: with no payment package installed, checkout and
the panel's order form offer none, and nothing is placed. The methods earlier versions built in
moved to their own plugins:

| Codes | Plugin |
| --- | --- |
| `cashondelivery` | `rusty-register-cash-on-delivery` |
| `moneytransfer` | `rusty-register-money-transfer` |
| `paypal_standard`, `paypal_smart_button` | `rusty-register-paypal` |
| `stripe` | `rusty-register-stripe` |
| `razorpay` | `rusty-register-razorpay` |
| `payu` | `rusty-register-payu` |
| `phonepe` | `rusty-register-phonepe` |
| `payglocal` | `rusty-register-payglocal` |

The codes are unchanged, so orders, transactions, settings rows and cart rule conditions that name
them keep working once the plugin is installed.

## Upgrading a shop

1. Add the plugins for the methods the shop offers and register their service providers next to
   `RustyRegisterServiceProvider`. Without them the shop has no payment method.
2. Run `laravel rusty-register:publish`. It keeps the files the application already has, so it
   warns about copies an earlier version published that now belong to the plugins. Once the
   plugins are installed, remove them from the application:
   - `resources/data/config/payment_methods.json`
   - the `sales.payment_methods.<code>` sections of `resources/data/config/core.json` (keep the
     `sales.payment_methods` group itself), or publish that file again with `--force` if the
     shop never changed it
   - `resources/views/{paypal,payu,razorpay}` and `resources/lang/{payglocal,paypal,payu,phonepe,razorpay,stripe}`
3. Saved settings (`core_config` rows such as `sales.payment_methods.moneytransfer.title`) stay
   as they are and apply once the plugin is back.

Orders paid with a method whose plugin is gone still show their payment: the panel, the order
grid, reports, invoices and the shop's order pages fall back to the title stored on the order
(`order_payment.method_title`), then to the code. Cart rule conditions keep offering the codes of
past orders and of existing conditions, and the shop's return request grid filters by the titles
of the customer's orders.

## What the core no longer has

- Routes and route names `cashier.*`, `paypal.*`, `payu.*`, `phonepe.*`, `razorpay.*`,
  `stripe.*`, `payglocal.*`, and the `cashier` configuration section. Plugins add their own.
- The CSRF exception for `stripe/*`. A plugin's webhook route opts out of CSRF itself.
- `payment::methods::Method`, `get_redirect_url` and the list of built-in methods. The remaining
  helpers in `payment::methods` read the registry.
- The `paypalStandard` view global and the `v-paypal-smart-button` component of the checkout view.
  The place order button is now wrapped in the render events
  `bagisto.shop.checkout.onepage.summary.place_order.before` and `.after`, where a plugin can
  add its own button.
- The listener that generated an invoice after `OrderSaved`. A plugin that offers
  "generate invoice" settings listens to `OrderSaved` itself.

## Writing a payment plugin

A plugin implements `payment::gateways::Gateway` and registers it from its provider's
`register`:

```rust
rusty_register::payment::gateways::register(app, Arc::new(MyMethod));
```

The core lists a method while `is_available(cart)` holds (check the cart's currency, items and
the method's `active` setting there), accepts it as the cart's payment only then, checks it again
before placing the order, stores the title from `listing()`, and sends the shopper to the URL
`checkout_redirect(order)` returns. A method paid on a provider's page returns that page; one paid
on the plugin's own page (such as a smart button) returns the plugin's route.

### Manual methods (paid offline)

A method paid outside the store, such as cash on delivery or a bank transfer, declares itself in
its provider's `boot`:

```rust
rusty_register::support::core::config::set(
    "payment_methods.moneytransfer",
    serde_json::json!({
        "title": "Money Transfer",
        "offline": true,
        "instructions_field": "mailing_address",
        "instructions_title": "admin::app.configuration.index.sales.payment-methods.mailing-address",
    }),
);
```

- `title` is the default title, read through `core.config_data` until the admin saves another.
- `offline: true` lets the method take the admin's manual orders and transactions. Only a method
  that is registered and declared offline is offered there, and its `is_available` is checked
  when the list is shown, when the method is chosen and when the order is placed. Online methods
  are never offered in the panel.
- `instructions_field` names a field of `sales.payment_methods.<code>` whose value the
  confirmation, the order pages and the emails show, under the translation key
  `instructions_title`.
- There is no `class`: the registry holds the method.

Its `checkout_redirect` returns `routes::url("shop.checkout.onepage.success")`; the core then
flashes the order for the standard confirmation page.

### Settings in the panel

The package's `config('core')` declares the `sales.payment_methods` group and no method. A plugin
adds its section from its provider's `boot`, replacing a section of the same key if the shop's copy
still has one:

```rust
let mut sections = config::get("core").cloned().unwrap_or_else(|| json!([]));
let list = sections.as_array_mut().expect("config('core') is a list");
list.retain(|section| section["key"] != "sales.payment_methods.moneytransfer");
list.push(json!({ "key": "sales.payment_methods.moneytransfer", "name": "...", "fields": [/* ... */] }));
config::set("core", sections);
```

The translation keys `admin::app.configuration.index.sales.payment-methods.cash-on-delivery`,
`money-transfer`, `instructions`, `mailing-address`, `generate-invoice`, `set-invoice-status`,
`set-order-status` and the common field names stay in the core's translations.
