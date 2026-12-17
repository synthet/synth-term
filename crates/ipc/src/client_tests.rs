use std::sync::Arc;

use async_trait::async_trait;
use warpui_core::r#async::block_on;
use warpui_core::r#async::executor::Background;

use super::Client;
use crate::protocol::ConnectionAddress;
use crate::{ServerBuilder, Service, ServiceImpl, service_caller};

struct EchoService;

impl Service for EchoService {
    type Request = String;
    type Response = String;
}

#[derive(Clone)]
struct EchoServiceImpl;

#[async_trait]
impl ServiceImpl for EchoServiceImpl {
    type Service = EchoService;

    async fn handle_request(&self, request: String) -> String {
        request
    }
}

#[test]
fn server_not_found_until_a_server_listens() {
    let executor = Arc::new(Background::new(2, |i| format!("ipc-client-test-{i}")));
    let address = ConnectionAddress::new();

    let err = block_on(Client::connect(address.clone(), executor.clone()))
        .err()
        .expect("nothing is listening yet");
    assert!(err.is_server_not_found(), "unexpected error: {err:?}");

    let (_server, address) = ServerBuilder::default()
        .with_fixed_address(address.to_string())
        .with_service(EchoServiceImpl)
        .build_and_run(executor.clone())
        .expect("server starts");
    let client = block_on(Client::connect(address, executor)).expect("client connects");
    let response =
        block_on(service_caller::<EchoService>(Arc::new(client)).call("hello".to_owned()))
            .expect("call succeeds");
    assert_eq!(response, "hello");
}
