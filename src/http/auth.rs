//! Bagisto's `admin` and `customer` session guards.
//!
//! Laravel for Rust registers one session guard per application, while Bagisto signs staff and
//! customers in separately, so the admin guard keeps the admin's ID under its own session key, the
//! way Laravel's `SessionGuard` does for a guard named `admin`.

pub mod admin {
    use laravel::hash;
    use laravel::prelude::*;

    use crate::models::user::{Admin, PermissionType};

    /// `login_{guard}_` followed by the SHA-1 of `Illuminate\Auth\SessionGuard`, as Laravel names it.
    pub const SESSION_KEY: &str = "login_admin_59ba36addc2b2f9401580f014c7f58ea4e30989d";

    /// The signed-in admin with their role, loaded once per request.
    pub async fn user(session: &Session) -> laravel::Result<Option<Admin>> {
        let Some(id) = session.get::<u32>(SESSION_KEY) else {
            return Ok(None);
        };

        laravel::context::once_for(id, |id| async move {
            Admin::query().with(Admin::role).filter(Admin::id.eq(id)).first().await
        })
        .await
    }

    pub async fn check(session: &Session) -> laravel::Result<bool> {
        Ok(user(session).await?.is_some())
    }

    /// `auth()->guard('admin')->attempt(['email' => .., 'password' => ..])`.
    pub async fn attempt(session: &Session, email: &str, password: &str) -> laravel::Result<Option<Admin>> {
        let Some(admin) = Admin::first_where(Admin::email.eq(email)).await? else {
            return Ok(None);
        };

        let Some(stored) = admin.password.as_ref() else {
            return Ok(None);
        };

        if !hash::check(password, stored).await {
            return Ok(None);
        }

        login(session, &admin)?;
        Ok(Some(admin))
    }

    pub fn login(session: &Session, admin: &Admin) -> laravel::Result<()> {
        session.regenerate()?;
        session.put(SESSION_KEY, admin.id);
        Ok(())
    }

    /// `bouncer()->hasPermission($permission)`: an admin whose role grants every permission, or
    /// whose role lists this one.
    pub fn has_permission(admin: Option<&Admin>, permission: &str) -> bool {
        let Some(role) = admin.and_then(|admin| admin.role.try_loaded()) else {
            return false;
        };
        role.permission_type == PermissionType::All || role.permission_keys().iter().any(|key| key == permission)
    }

    pub fn logout(session: &Session) {
        session.forget(SESSION_KEY);
    }
}

pub mod customer {
    use laravel::hash;
    use laravel::prelude::*;

    use crate::models::customer::Customer;

    /// `login_{guard}_` followed by the SHA-1 of `Illuminate\Auth\SessionGuard`, as Laravel names it.
    pub const SESSION_KEY: &str = "login_customer_59ba36addc2b2f9401580f014c7f58ea4e30989d";

    /// `auth()->guard('customer')->user()`: the customer whose ID the session keeps.
    pub async fn user(session: &Session) -> laravel::Result<Option<Customer>> {
        let Some(id) = session.get::<u32>(SESSION_KEY) else {
            return Ok(None);
        };

        Customer::find(id).await
    }

    pub async fn check(session: &Session) -> laravel::Result<bool> {
        Ok(user(session).await?.is_some())
    }

    /// `auth()->guard('customer')->attempt(['email' => .., 'password' => .., 'channel_id' => ..])`:
    /// the customer of the channel with the email signs in when the password matches.
    pub async fn attempt(
        session: &Session,
        email: &str,
        password: &str,
        channel_id: Option<u32>,
    ) -> laravel::Result<Option<Customer>> {
        let mut query = Customer::query().filter(Customer::email.eq(email));
        query = match channel_id {
            Some(channel_id) => query.filter(Customer::channel_id.eq(channel_id)),
            None => query.filter(Customer::channel_id.is_null()),
        };

        let Some(customer) = query.first().await? else {
            return Ok(None);
        };

        let Some(stored) = customer.password.as_ref() else {
            return Ok(None);
        };

        if !hash::check(password, stored).await {
            return Ok(None);
        }

        login(session, &customer)?;
        Ok(Some(customer))
    }

    /// `auth()->guard('customer')->login($customer)`.
    pub fn login(session: &Session, customer: &Customer) -> laravel::Result<()> {
        session.regenerate()?;
        session.put(SESSION_KEY, customer.id);
        Ok(())
    }

    /// `auth()->guard('customer')->logout()`.
    pub fn logout(session: &Session) {
        session.forget(SESSION_KEY);
    }
}
