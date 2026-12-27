//! The names these modules had while an app was called a "frontend app".

#[deprecated(note = "use `crud_app_create`")]
pub mod crud_frontend_app_create {
    pub use crate::crud_app_create::create_app as create_frontend_app;
}

#[deprecated(note = "use `crud_app_deploy_config`")]
pub mod crud_frontend_app_deploy_config {
    pub use crate::crud_app_deploy_config::get_deploy_config;
}

#[deprecated(note = "use `crud_app_domains`")]
pub mod crud_frontend_app_domains {
    pub use crate::crud_app_domains::add_app_domain as add_frontend_app_domain;
    pub use crate::crud_app_domains::list_app_domains as list_frontend_app_domains;
    pub use crate::crud_app_domains::remove_app_domain as remove_frontend_app_domain;
    pub use crate::crud_app_domains::verify_app_domain as verify_frontend_app_domain;
}

#[deprecated(note = "use `crud_app_read`")]
pub mod crud_frontend_app_read {
    pub use crate::crud_app_read::get_app as get_frontend_app;
    pub use crate::crud_app_read::get_apps_by_project as get_frontend_apps_by_project;
}

#[deprecated(note = "use `crud_app_update_deploy_config`")]
pub mod crud_frontend_app_update_deploy_config {
    pub use crate::crud_app_update_deploy_config::update_deploy_config;
}
