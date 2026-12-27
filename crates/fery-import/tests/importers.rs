use fery_core::{AuthRef, Protocol};
use fery_import::{import_aws_files, import_filezilla_file, import_ssh_file};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("importers")
        .join(name)
}

#[test]
fn imports_ssh_config_fixture() {
    let res = import_ssh_file(&fixture("ssh_config")).expect("ssh import");
    assert_eq!(res.profiles.len(), 3);
    assert!(
        res.warnings
            .iter()
            .any(|w| w.contains("*.internal.example.com"))
    );

    let prod = res
        .profiles
        .iter()
        .find(|p| p.name == "prod-web")
        .expect("prod-web");
    assert_eq!(prod.protocol, Protocol::Sftp);
    assert_eq!(prod.host.as_deref(), Some("prod-web.example.com"));
    assert_eq!(prod.port, Some(2222));
    assert_eq!(prod.username.as_deref(), Some("deploy"));
    assert_eq!(
        prod.auth,
        AuthRef::SshKeyFile {
            path: PathBuf::from("~/.ssh/id_prod_ed25519")
        }
    );
    assert_eq!(
        prod.options.get("proxy_jump").map(String::as_str),
        Some("bastion.example.com")
    );

    let staging = res
        .profiles
        .iter()
        .find(|p| p.name == "staging")
        .expect("staging");
    assert_eq!(staging.port, Some(22));
    assert_eq!(
        staging.auth,
        AuthRef::SshKeyFile {
            path: PathBuf::from("~/.ssh/id_ed25519")
        }
    );
}

#[test]
fn imports_aws_and_r2_fixtures_without_secrets() {
    let res = import_aws_files(&fixture("aws_config"), Some(&fixture("aws_credentials")))
        .expect("aws import");
    assert_eq!(res.profiles.len(), 3);

    let r2 = res
        .profiles
        .iter()
        .find(|p| p.name == "aws-r2-assets")
        .expect("r2");
    assert_eq!(r2.protocol, Protocol::R2);
    assert_eq!(r2.region.as_deref(), Some("auto"));
    assert_eq!(
        r2.auth,
        AuthRef::AwsProfile {
            profile: "r2-assets".to_string()
        }
    );

    let minio = res
        .profiles
        .iter()
        .find(|p| p.name == "aws-minio-local")
        .expect("minio");
    assert_eq!(minio.protocol, Protocol::Minio);
    assert!(
        res.warnings
            .iter()
            .any(|w| w.contains("secrets not copied into Fery"))
    );
}

#[test]
fn imports_filezilla_fixture_and_strips_passwords() {
    let res = import_filezilla_file(&fixture("filezilla_sitemanager.xml")).expect("fz import");
    assert_eq!(res.profiles.len(), 3);

    let web = res
        .profiles
        .iter()
        .find(|p| p.name == "Web01 SFTP")
        .expect("web01");
    assert_eq!(web.protocol, Protocol::Sftp);
    assert_eq!(web.port, Some(2222));
    assert_eq!(web.root.as_deref(), Some("/var/www"));
    assert!(
        res.warnings
            .iter()
            .any(|w| w.contains("stripped embedded FileZilla password"))
    );

    let s3 = res
        .profiles
        .iter()
        .find(|p| p.name == "Assets S3")
        .expect("s3");
    assert_eq!(s3.protocol, Protocol::S3);
}
