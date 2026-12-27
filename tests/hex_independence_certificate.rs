use hex_harbor::hex_independence::{
    full_study_mask, independent_set_polynomial, OrbitCertificate, RowProfileCertificate,
    StudyError,
};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn detached_burnside_certificate_rejects_tampering_and_noncanonical_encoding() {
    for radius in 0..=4 {
        let cert = OrbitCertificate::build(radius, full_study_mask(radius).unwrap()).unwrap();
        let encoded = cert.encode();
        assert_eq!(OrbitCertificate::decode(&encoded).unwrap(), cert);
        cert.verify().unwrap();
        let mut bad = cert.clone();
        bad.report.orbits[0] += 1;
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.report.fixed[0].coefficients[0] += 1;
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.report.fixed.pop();
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.report.fixed.swap(0, 1);
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        assert!(OrbitCertificate::decode(&(encoded + "\n")).is_err());
    }
    for allowed in 0..=127 {
        OrbitCertificate::build(1, allowed)
            .unwrap()
            .verify()
            .unwrap();
    }
    assert!(OrbitCertificate::decode("hex-orbits-v1\nradius=01\nallowed=0\norbits=1\n").is_err());
    assert!(OrbitCertificate::decode(&"0".repeat(32_769)).is_err());
}

#[test]
fn standalone_study_archive_reproduces_and_compiles_outside_checkout() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let area = std::env::temp_dir().join(format!(
        "hex-orbit-study-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&area).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(area.clone());
    let script = root.join("tools/package_hex_independence_study.py");
    for archive in ["one.tar.gz", "two.tar.gz"] {
        let status = Command::new("python3")
            .arg(&script)
            .arg(area.join(archive))
            .current_dir(&area)
            .status()
            .unwrap();
        assert!(status.success());
    }
    assert_eq!(
        std::fs::read(area.join("one.tar.gz")).unwrap(),
        std::fs::read(area.join("two.tar.gz")).unwrap()
    );
    let status = Command::new("python3")
        .args([
            "-c",
            "import tarfile; t=tarfile.open('one.tar.gz'); t.extractall(filter='data')",
        ])
        .current_dir(&area)
        .status()
        .unwrap();
    assert!(status.success());
    let binary = area.join("hex-orbits");
    let compiled = Command::new("rustc")
        .args(["--edition=2021", "-O", "study/hex_orbits.rs", "-o"])
        .arg(&binary)
        .current_dir(&area)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let result = Command::new(&binary)
        .args(["orbit", "4", "full"])
        .current_dir(&area)
        .output()
        .unwrap();
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
        OrbitCertificate::decode(&text)
            .unwrap()
            .report
            .orbits
            .iter()
            .sum::<u64>(),
        277_063_446
    );
    let verify = |command: &str, data: &str| {
        let mut child = Command::new(&binary)
            .arg(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .current_dir(&area)
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(data.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let good = verify("verify", &text);
    assert!(good.status.success());
    assert!(String::from_utf8_lossy(&good.stdout).contains("277063446"));
    assert!(
        !verify("verify", &text.replacen("orbits=1,9,", "orbits=1,8,", 1))
            .status
            .success()
    );
    let rows = Command::new(&binary)
        .args(["rows", "4", "full"])
        .current_dir(&area)
        .output()
        .unwrap();
    assert!(rows.status.success());
    let rows = String::from_utf8(rows.stdout).unwrap();
    let evidence = RowProfileCertificate::decode(&rows).unwrap();
    assert_eq!(evidence.polynomial.iter().sum::<u64>(), 3_322_809_333);
    assert_eq!(evidence.states.len(), 335);
    assert_eq!(
        evidence
            .states
            .iter()
            .map(|state| state.predecessors.len())
            .sum::<usize>(),
        3123
    );
    let result = verify("verify-rows", &rows);
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains("3322809333"));
    assert!(!verify(
        "verify-rows",
        &rows.replacen("state=0:0:0:1,", "state=0:0:0:2,", 1)
    )
    .status
    .success());
}

#[test]
fn detached_row_profiles_certify_every_transition_and_reject_tampering() {
    for radius in 0..=4 {
        let allowed = full_study_mask(radius).unwrap();
        let cert = RowProfileCertificate::build(radius, allowed).unwrap();
        let encoded = cert.encode();
        assert_eq!(RowProfileCertificate::decode(&encoded).unwrap(), cert);
        assert_eq!(
            cert.polynomial,
            independent_set_polynomial(radius, allowed).unwrap()
        );
        cert.verify().unwrap();
        let mut bad = cert.clone();
        bad.states[0].coefficients[0] += 1;
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.states[0].predecessors.clear();
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.states[0].predecessors.push(1);
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.states[0].row += 1;
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.states.pop();
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.states.insert(0, cert.states[0].clone());
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        let mut bad = cert.clone();
        bad.polynomial[0] += 1;
        assert_eq!(bad.verify(), Err(StudyError::Certificate));
        assert!(RowProfileCertificate::decode(&(encoded + "\n")).is_err());
    }
    for allowed in 0..=127 {
        let cert = RowProfileCertificate::build(1, allowed).unwrap();
        cert.verify().unwrap();
        assert_eq!(
            cert.polynomial,
            independent_set_polynomial(1, allowed).unwrap()
        );
    }
    for allowed in [0, 1, 341, 262_143, 0x55555, 0x7ffff] {
        let cert = RowProfileCertificate::build(2, allowed).unwrap();
        cert.verify().unwrap();
        assert_eq!(
            cert.polynomial,
            independent_set_polynomial(2, allowed).unwrap()
        );
    }
}
