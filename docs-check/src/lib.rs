//! Every markdown page under `docs/` is pulled in here, so rustdoc compiles
//! each ```rust fence in it as a doctest. A fence that stops matching the
//! crates fails `cargo test --doc` and so fails CI. Fences that are prose
//! rather than programs, or that teach a crate Toxi does not depend on, are
//! marked `ignore` in the page itself and say why.
//!
//! `gen-lib.sh` writes this file. Do not edit it by hand.
#![allow(rustdoc::broken_intra_doc_links, rustdoc::bare_urls, rustdoc::invalid_html_tags)]

#[doc = include_str!("../../docs/api.md")]
pub mod page_api {}

#[doc = include_str!("../../docs/authentication.md")]
pub mod page_authentication {}

#[doc = include_str!("../../docs/book/appendix.md")]
pub mod page_book_appendix {}

#[doc = include_str!("../../docs/book/architecture.md")]
pub mod page_book_architecture {}

#[doc = include_str!("../../docs/book/authentication.md")]
pub mod page_book_authentication {}

#[doc = include_str!("../../docs/book/cli.md")]
pub mod page_book_cli {}

#[doc = include_str!("../../docs/book/configuration.md")]
pub mod page_book_configuration {}

#[doc = include_str!("../../docs/book/database.md")]
pub mod page_book_database {}

#[doc = include_str!("../../docs/book/docker-deployment.md")]
pub mod page_book_docker_deployment {}

#[doc = include_str!("../../docs/book/error-handling.md")]
pub mod page_book_error_handling {}

#[doc = include_str!("../../docs/book/extractors.md")]
pub mod page_book_extractors {}

#[doc = include_str!("../../docs/book/features.md")]
pub mod page_book_features {}

#[doc = include_str!("../../docs/book/framework-guide.md")]
pub mod page_book_framework_guide {}

#[doc = include_str!("../../docs/book/graphql.md")]
pub mod page_book_graphql {}

#[doc = include_str!("../../docs/book/grpc.md")]
pub mod page_book_grpc {}

#[doc = include_str!("../../docs/book/handler-patterns.md")]
pub mod page_book_handler_patterns {}

#[doc = include_str!("../../docs/book/hello-world.md")]
pub mod page_book_hello_world {}

#[doc = include_str!("../../docs/book/http-client.md")]
pub mod page_book_http_client {}

#[doc = include_str!("../../docs/book/installation.md")]
pub mod page_book_installation {}

#[doc = include_str!("../../docs/book/intro.md")]
pub mod page_book_intro {}

#[doc = include_str!("../../docs/book/jobs.md")]
pub mod page_book_jobs {}

#[doc = include_str!("../../docs/book/middleware.md")]
pub mod page_book_middleware {}

#[doc = include_str!("../../docs/book/migration_2_2_to_2_3.md")]
pub mod page_book_migration_2_2_to_2_3 {}

#[doc = include_str!("../../docs/book/migration-adoption.md")]
pub mod page_book_migration_adoption {}

#[doc = include_str!("../../docs/book/migration-guides/kafka-idempotency.md")]
pub mod page_book_migration_guides_kafka_idempotency {}

#[doc = include_str!("../../docs/book/migration-guides/postgres-analytics.md")]
pub mod page_book_migration_guides_postgres_analytics {}

#[doc = include_str!("../../docs/book/migration-guides/redis-session-compat.md")]
pub mod page_book_migration_guides_redis_session_compat {}

#[doc = include_str!("../../docs/book/migration-guides/sequelize-to-toxi.md")]
pub mod page_book_migration_guides_sequelize_to_toxi {}

#[doc = include_str!("../../docs/book/migration-guides/socketio-bridge.md")]
pub mod page_book_migration_guides_socketio_bridge {}

#[doc = include_str!("../../docs/book/observability.md")]
pub mod page_book_observability {}

#[doc = include_str!("../../docs/book/openapi.md")]
pub mod page_book_openapi {}

#[doc = include_str!("../../docs/book/orm-deep-dive.md")]
pub mod page_book_orm_deep_dive {}

#[doc = include_str!("../../docs/book/pdf-export.md")]
pub mod page_book_pdf_export {}

#[doc = include_str!("../../docs/book/performance.md")]
pub mod page_book_performance {}

#[doc = include_str!("../../docs/book/plugins.md")]
pub mod page_book_plugins {}

#[doc = include_str!("../../docs/book/production.md")]
pub mod page_book_production {}

#[doc = include_str!("../../docs/book/realtime.md")]
pub mod page_book_realtime {}

#[doc = include_str!("../../docs/book/requests.md")]
pub mod page_book_requests {}

#[doc = include_str!("../../docs/book/responses.md")]
pub mod page_book_responses {}

#[doc = include_str!("../../docs/book/routing.md")]
pub mod page_book_routing {}

#[doc = include_str!("../../docs/book/serverless.md")]
pub mod page_book_serverless {}

#[doc = include_str!("../../docs/book/storage.md")]
pub mod page_book_storage {}

#[doc = include_str!("../../docs/book/subcrates/api-map.md")]
pub mod page_book_subcrates_api_map {}

#[doc = include_str!("../../docs/book/subcrates/core-stack.md")]
pub mod page_book_subcrates_core_stack {}

#[doc = include_str!("../../docs/book/subcrates/data-stack.md")]
pub mod page_book_subcrates_data_stack {}

#[doc = include_str!("../../docs/book/subcrates/overview.md")]
pub mod page_book_subcrates_overview {}

#[doc = include_str!("../../docs/book/subcrates/security-stack.md")]
pub mod page_book_subcrates_security_stack {}

#[doc = include_str!("../../docs/book/subcrates/tooling.md")]
pub mod page_book_subcrates_tooling {}

#[doc = include_str!("../../docs/book/subcrates/web-stack.md")]
pub mod page_book_subcrates_web_stack {}

#[doc = include_str!("../../docs/book/SUMMARY.md")]
pub mod page_book_summary {}

#[doc = include_str!("../../docs/book/templates.md")]
pub mod page_book_templates {}

#[doc = include_str!("../../docs/book/testing.md")]
pub mod page_book_testing {}

#[doc = include_str!("../../docs/book/toxi-complete-handbook.md")]
pub mod page_book_toxi_complete_handbook {}

#[doc = include_str!("../../docs/book/upgrading-to-4.md")]
pub mod page_book_upgrading_to_4 {}

#[doc = include_str!("../../docs/book/uploads.md")]
pub mod page_book_uploads {}

#[doc = include_str!("../../docs/book/versioning.md")]
pub mod page_book_versioning {}

#[doc = include_str!("../../docs/book/whats-new-2_3_3.md")]
pub mod page_book_whats_new_2_3_3 {}

#[doc = include_str!("../../docs/cli.md")]
pub mod page_cli {}

#[doc = include_str!("../../docs/configuration.md")]
pub mod page_configuration {}

#[doc = include_str!("../../docs/core-concepts.md")]
pub mod page_core_concepts {}

#[doc = include_str!("../../docs/database.md")]
pub mod page_database {}

#[doc = include_str!("../../docs/deployment-aws.md")]
pub mod page_deployment_aws {}

#[doc = include_str!("../../docs/deployment-azure.md")]
pub mod page_deployment_azure {}

#[doc = include_str!("../../docs/deployment-gcp.md")]
pub mod page_deployment_gcp {}

#[doc = include_str!("../../docs/features.md")]
pub mod page_features {}

#[doc = include_str!("../../docs/framework.md")]
pub mod page_framework {}

#[doc = include_str!("../../docs/getting-started.md")]
pub mod page_getting_started {}

#[doc = include_str!("../../docs/grpc.md")]
pub mod page_grpc {}

#[doc = include_str!("../../docs/http-client.md")]
pub mod page_http_client {}

#[doc = include_str!("../../docs/middleware.md")]
pub mod page_middleware {}

#[doc = include_str!("../../docs/migration_2_2_to_2_3.md")]
pub mod page_migration_2_2_to_2_3 {}

#[doc = include_str!("../../docs/migration-from-actix.md")]
pub mod page_migration_from_actix {}

#[doc = include_str!("../../docs/migration-from-axum.md")]
pub mod page_migration_from_axum {}

#[doc = include_str!("../../docs/migration-from-rocket.md")]
pub mod page_migration_from_rocket {}

#[doc = include_str!("../../docs/migration-guide.md")]
pub mod page_migration_guide {}

#[doc = include_str!("../../docs/observability.md")]
pub mod page_observability {}

#[doc = include_str!("../../docs/production-guide.md")]
pub mod page_production_guide {}

#[doc = include_str!("../../docs/README.md")]
pub mod page_readme {}

#[doc = include_str!("../../docs/responses.md")]
pub mod page_responses {}

#[doc = include_str!("../../docs/serverless.md")]
pub mod page_serverless {}

#[doc = include_str!("../../docs/templating.md")]
pub mod page_templating {}

#[doc = include_str!("../../docs/upgrading-to-4.md")]
pub mod page_upgrading_to_4 {}

#[doc = include_str!("../../docs/uploads.md")]
pub mod page_uploads {}

