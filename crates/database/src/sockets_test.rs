use crate::config::Config;
use crate::sockets::SocketConnect;

#[test]
fn a_url_the_driver_cannot_read_is_refused_before_any_connection() {
    assert!(SocketConnect::new(&Config::new("postgres://localhost:99999999/app")).is_err());
}

#[test]
fn a_url_that_asks_for_tls_builds_a_rustls_connector() {
    assert!(SocketConnect::new(&Config::new("postgres://localhost/app").ssl(true)).is_ok());
}
