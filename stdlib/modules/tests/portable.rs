#![cfg(all(feature = "full", any(target_os = "macos", windows)))]
use rustv_modules::{encoding,io,vault};
use std::sync::Arc;
#[test]
fn private_local_resources() {
    let runtime=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let temp=tempfile::tempdir().unwrap();
        std::env::set_var("XDG_DATA_HOME",temp.path().join("data"));
        let endpoint=temp.path().join("mcp/daemon.sock");
        let listener=io::rv_local_bind(endpoint.clone()).await.unwrap().unwrap();
        let client=io::rv_local_connect(endpoint,2000).await.unwrap().unwrap();
        let server=io::rv_local_accept(listener,2000).await.unwrap().unwrap();
        io::rv_local_write_line(client,"local λ frame".into()).await.unwrap();
        assert_eq!(io::rv_local_read_line(server,1024).await.unwrap().as_deref(),Some("local λ frame"));
        let dir=temp.path().join("credentials");
        vault::rv_set(dir.clone(),"fixture".into(),"non-secret test value".into()).await.unwrap();
        assert_eq!(vault::rv_get(dir.clone(),"fixture".into()).await.unwrap().as_deref(),Some("non-secret test value"));
        let bytes=std::fs::read(dir.join("entries")).unwrap();
        assert!(!bytes.windows(10).any(|w|w==b"non-secret"));
        assert!(vault::rv_delete(dir,"fixture".into()).await.unwrap());
        // NIST AES-256-GCM empty plaintext, zero key and 96-bit IV.
        let tag=Arc::<[u8]>::from([0x53,0x0f,0x8a,0xfb,0xc7,0x45,0x36,0xb9,0xa9,0x63,0xb4,0xf1,0xc4,0xcb,0x73,0x8b]);
        let plain=encoding::rv_open_aes256_gcm(Arc::from([0;32]),Arc::from([0;12]),tag,Arc::from([])).await.unwrap();
        assert!(plain.is_empty());
        assert!(encoding::rv_open_aes256_gcm(Arc::from([0;32]),Arc::from([0;12]),Arc::from([0;16]),Arc::from([])).await.is_err());
    });
}
