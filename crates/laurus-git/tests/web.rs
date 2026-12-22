use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_git::{Error, Fetched, Merged, Progress, Pushed, Repository, Tracks};
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::{
    RootCertStore, ServerConfig,
    crypto::ring,
    pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
    server::WebPkiClientVerifier,
};

use crate::{
    Scratch, appended, committed, opened,
    served::{Served, Shelf, bare_in, reaching},
    weighty,
};

const ROCK: &str = "rock.glb";
const BYTES: &[u8] = &[7; 9000];
const NOWHERE: &str = "http://nowhere.invalid";
const THIS_MACHINE: &str = "127.0.0.1";

struct Authority {
    issuer: CertifiedIssuer<'static, KeyPair>,
    folder: PathBuf,
}

impl Authority {
    fn in_folder(folder: PathBuf) -> Self {
        let mut params = CertificateParams::new(Vec::new()).expect("a name");

        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);

        let key = KeyPair::generate().expect("a key");
        let issuer = CertifiedIssuer::self_signed(params, key).expect("an authority");

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("authority.pem"), issuer.pem()).expect("a file");

        Self { issuer, folder }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    fn vouches_for_a_client(&self) {
        let key = KeyPair::generate().expect("a key");
        let certificate = CertificateParams::new(vec!["someone".to_owned()])
            .expect("a name")
            .signed_by(&key, &self.issuer)
            .expect("a certificate");

        fs::write(self.path("client.pem"), certificate.pem()).expect("a file");
        fs::write(self.path("client.key"), key.serialize_pem()).expect("a file");
    }

    #[expect(deprecated)]
    fn serves(&self, asks_who_comes: bool) -> Arc<ServerConfig> {
        let key = KeyPair::generate().expect("a key");
        let certificate = CertificateParams::new(vec![THIS_MACHINE.to_owned()])
            .expect("a name")
            .signed_by(&key, &self.issuer)
            .expect("a certificate");
        let secret = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));

        let provider = Arc::new(ring::default_provider());
        let building = ServerConfig::builder_with_provider(Arc::clone(&provider))
            .with_safe_default_protocol_versions()
            .expect("versions");

        let building = if asks_who_comes {
            let mut roots = RootCertStore::empty();

            roots.add(self.issuer.der().clone()).expect("a root");
            building.with_client_cert_verifier(
                WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider)
                    .build()
                    .expect("a verifier"),
            )
        } else {
            building.with_no_client_auth()
        };

        Arc::new(
            building
                .with_single_cert(vec![certificate.der().clone()], secret)
                .expect("a server's configuration"),
        )
    }
}

fn with_a_rock(folder: &Path, url: &str, configured: &str) -> Repository {
    drop(reaching(folder, url));
    appended(&folder.join(".git/config"), configured);

    let repository = opened(folder);

    repository
        .track(&[Tracks::Extension("glb".to_owned())])
        .expect("tracked");
    weighty(folder, ROCK, BYTES);
    committed(&repository, &[".gitattributes", ROCK], "Begin");

    repository
}

fn fetches_a_rock(folder: &Path, url: &str, configured: &str) {
    drop(reaching(folder, url));
    appended(&folder.join(".git/config"), configured);

    let repository = opened(folder);

    let progress = Progress::default();
    let pulled = repository.pull(&progress).expect("pulled");

    assert_eq!(pulled.merged, Merged::FastForwarded { commits: 1 });
    assert!(pulled.unfetched.is_none(), "{:?}", pulled.unfetched);
    assert_eq!(fs::read(folder.join(ROCK)).expect("a rock"), BYTES);
    assert_eq!(
        repository.fetch_large_files(&progress).expect("nothing"),
        Fetched::default()
    );
}

fn fails(pushed: &Result<Pushed, Error>) {
    assert!(matches!(pushed, Err(Error::Git { .. })), "{pushed:?}");
}

#[test]
fn commits_and_large_files_go_through_the_proxy_gits_configuration_names_for_their_host() {
    let scratch = Scratch::made();
    let shelf = Shelf {
        origin: Some(NOWHERE.to_owned()),
        ..Shelf::in_folder(scratch.path("shelf"))
    };

    let served = Served::with(&bare_in(&scratch), shelf);
    let url = format!("{NOWHERE}/game.git");
    let through = format!("[http \"{NOWHERE}\"]\n\tproxy = {}\n", served.origin());

    let without = with_a_rock(&scratch.path("without"), &url, "");
    let elsewhere = with_a_rock(
        &scratch.path("elsewhere"),
        &url,
        &through.replace("nowhere", "somewhere"),
    );
    let one = with_a_rock(&scratch.path("one"), &url, &through);
    let progress = Progress::default();

    fails(&without.push(&progress));
    fails(&elsewhere.push(&progress));

    assert_eq!(
        one.push(&progress).expect("pushed"),
        Pushed::Sent { commits: 1 }
    );
    assert!(served.shelf.holds(BYTES));

    fetches_a_rock(
        &scratch.path("two"),
        &url,
        &format!(
            "[http]\n\tproxy = {NOWHERE}:1\n[remote \"origin\"]\n\tproxy = {}\n",
            served.origin()
        ),
    );
}

#[test]
fn a_host_whose_certificate_the_configuration_vouches_for_is_trusted_and_no_other() {
    let scratch = Scratch::made();
    let authority = Authority::in_folder(scratch.path("authority"));
    let another = Authority::in_folder(scratch.path("another"));
    let trusting = |authority: &Authority| {
        format!(
            "[http]\n\tsslCAInfo = {}\n",
            authority.path("authority.pem").display()
        )
    };

    let mut shelf = Shelf::in_folder(scratch.path("shelf"));

    shelf.is_behind_tls = true;

    let served = Served::behind(&bare_in(&scratch), shelf, Some(authority.serves(false)));
    let url = served.url_of("game.git");
    let progress = Progress::default();

    let stranger = with_a_rock(&scratch.path("stranger"), &url, "");
    let misled = with_a_rock(&scratch.path("misled"), &url, &trusting(&another));
    let one = with_a_rock(&scratch.path("one"), &url, &trusting(&authority));

    fails(&stranger.push(&progress));
    fails(&misled.push(&progress));
    one.push(&progress).expect("pushed");

    assert!(served.shelf.holds(BYTES));

    fetches_a_rock(
        &scratch.path("two"),
        &url,
        &format!(
            "[http]\n\tsslCAPath = {}\n",
            scratch.path("authority").display()
        ),
    );
    fetches_a_rock(
        &scratch.path("three"),
        &url,
        &format!("[http \"{}\"]\n\tsslVerify = false\n", served.origin()),
    );
}

#[test]
fn a_host_that_asks_for_a_certificate_is_shown_the_one_configured() {
    let scratch = Scratch::made();
    let authority = Authority::in_folder(scratch.path("authority"));

    authority.vouches_for_a_client();

    let mut shelf = Shelf::in_folder(scratch.path("shelf"));

    shelf.is_behind_tls = true;

    let served = Served::behind(&bare_in(&scratch), shelf, Some(authority.serves(true)));
    let url = served.url_of("game.git");
    let trusting = format!(
        "[http]\n\tsslCAInfo = {}\n",
        authority.path("authority.pem").display()
    );
    let shown = format!(
        "{trusting}\tsslCert = {}\n\tsslKey = {}\n",
        authority.path("client.pem").display(),
        authority.path("client.key").display()
    );
    let progress = Progress::default();

    let nobody = with_a_rock(&scratch.path("nobody"), &url, &trusting);
    let someone = with_a_rock(&scratch.path("someone"), &url, &shown);

    fails(&nobody.push(&progress));
    someone.push(&progress).expect("pushed");

    assert!(served.shelf.holds(BYTES));

    fetches_a_rock(&scratch.path("two"), &url, &shown);
}

#[test]
fn a_certificate_that_cannot_be_read_is_named_before_anything_is_reached() {
    let scratch = Scratch::made();
    let broken = scratch.path("broken.pem");

    fs::write(&broken, "-----BEGIN CERTIFICATE-----\nnone\n").expect("a file");

    let repository = with_a_rock(
        &scratch.path("one"),
        &format!("{NOWHERE}/game.git"),
        &format!("[http]\n\tsslCAInfo = {}\n", broken.display()),
    );

    assert!(matches!(
        repository.push(&Progress::default()),
        Err(Error::NotACertificate { path, .. }) if path == broken
    ));
}

#[test]
fn a_header_the_configuration_adds_for_a_host_lets_one_in_there() {
    const SECRET: &str = "Basic YWRhOnNlY3JldA==";

    let scratch = Scratch::made();
    let shelf = Shelf {
        knows: Some(SECRET.to_owned()),
        ..Shelf::in_folder(scratch.path("shelf"))
    };

    let served = Served::with(&bare_in(&scratch), shelf);
    let url = served.url_of("game.git");
    let progress = Progress::default();

    let nobody = with_a_rock(&scratch.path("nobody"), &url, "");
    let someone = with_a_rock(
        &scratch.path("someone"),
        &url,
        &format!(
            "[http \"{}\"]\n\textraHeader = Authorization: {SECRET}\n",
            served.origin()
        ),
    );

    assert!(matches!(nobody.push(&progress), Err(Error::Unknown { .. })));

    someone.push(&progress).expect("pushed");

    assert!(served.shelf.holds(BYTES));
}
