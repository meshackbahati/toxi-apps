//! The extra listeners: HTTP/2 cleartext, TLS, and HTTP/3 behind a feature.
//! The demo runs none of them; the proxy in front speaks h2 and h3.

use toxi::prelude::*;

use crate::config::Settings;

pub fn spawn_extra(cfg: &Settings, router: &Router) {
    let limit = cfg.limits.upload_bytes + (64 << 10);

    if !cfg.skip_h2 {
        let (router, addr) = (router.clone(), (cfg.host.clone(), cfg.h2_port));
        tokio::spawn(async move {
            let res = Server::new(router)
                .with_http_version(HttpVersion::Auto)
                .with_body_limit(limit)
                .workers(1)
                .listen((addr.0.as_str(), addr.1))
                .await;
            if let Err(e) = res {
                log::error!("h2c listener stopped: {e}");
            }
        });
    }

    let have_cert = std::path::Path::new(&cfg.cert).exists();
    if have_cert && !cfg.skip_tls {
        let router = router.clone();
        let tls = toxi::tls::TlsConfig::new(cfg.cert.clone(), cfg.key.clone());
        let addr = format!("{}:{}", cfg.host, cfg.tls_port);
        tokio::spawn(async move {
            let Ok(addr) = addr.parse() else {
                log::error!("bad TLS address {addr}");
                return;
            };
            let res = toxi::tls::SecureServer::new(router)
                .with_tls(tls)
                .with_http_version(HttpVersion::Auto)
                .with_body_limit(limit)
                .listen(addr)
                .await;
            if let Err(e) = res {
                log::error!("tls listener stopped: {e}");
            }
        });
    } else if !cfg.skip_tls {
        log::info!("no certificate at {}, TLS listener not started", cfg.cert);
    }

    // HTTP/3 is UDP, so it can share the TLS port number with the TCP
    // listener above
    #[cfg(feature = "http3")]
    if have_cert {
        let router = router.clone();
        let tls = toxi::tls::TlsConfig::new(cfg.cert.clone(), cfg.key.clone());
        let addr = format!("{}:{}", cfg.host, cfg.h3_port);
        tokio::spawn(async move {
            let Ok(addr) = addr.parse() else { return };
            let res = toxi::server::Http3Server::new(router)
                .with_body_limit(limit)
                .listen_tls(addr, &tls)
                .await;
            if let Err(e) = res {
                log::error!("h3 listener stopped: {e}");
            }
        });
        log::info!("http3 on udp :{}", cfg.h3_port);
    }
}
