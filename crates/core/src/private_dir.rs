//! A folder outside the player's profile that only the player can modify,
//! because the game loads what it contains.

use std::{
    io,
    path::{Path, PathBuf},
};

pub fn shared_dir() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
    }
    #[cfg(target_os = "macos")]
    {
        PathBuf::from("/Users/Shared")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        PathBuf::from("/var/tmp")
    }
}

fn not_ours(dir: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("un autre utilisateur peut modifier {}", dir.display()),
    )
}

#[cfg(unix)]
pub fn current_user_id() -> io::Result<String> {
    Ok(unsafe { libc::geteuid() }.to_string())
}

#[cfg(unix)]
pub fn create_private_dir(dir: &Path) -> io::Result<()> {
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, MetadataExt},
    };
    match fs::DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let m = fs::symlink_metadata(dir)?;
            if m.file_type().is_dir()
                && m.uid() == unsafe { libc::geteuid() }
                && m.mode() & 0o022 == 0
            {
                Ok(())
            } else {
                Err(not_ours(dir))
            }
        }
        Err(e) => Err(e),
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::{
        ffi::OsStr,
        os::windows::{ffi::OsStrExt, fs::MetadataExt},
    };
    use windows::{
        core::{PCWSTR, PWSTR},
        Win32::{
            Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL, PSID},
            Security::Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
                GetNamedSecurityInfoW, SE_FILE_OBJECT,
            },
            Security::{
                GetTokenInformation, TokenUser, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
                SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
            },
            Storage::FileSystem::CreateDirectoryW,
            System::Threading::{GetCurrentProcess, OpenProcessToken},
        },
    };
    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }
    fn err(e: windows::core::Error) -> io::Error {
        io::Error::from_raw_os_error((e.code().0 & 0xffff) as i32)
    }
    unsafe fn sid_string(sid: PSID) -> io::Result<String> {
        let mut p = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut p).map_err(err)?;
        let result = p
            .to_string()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
        let _ = LocalFree(HLOCAL(p.0.cast()));
        result
    }
    pub fn current_user_id() -> io::Result<String> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).map_err(err)?;
            let result = (|| {
                let mut size = 0;
                let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
                let mut buf = vec![0u64; (size as usize + 7) / 8];
                GetTokenInformation(
                    token,
                    TokenUser,
                    Some(buf.as_mut_ptr().cast()),
                    size,
                    &mut size,
                )
                .map_err(err)?;
                sid_string((*(buf.as_ptr() as *const TOKEN_USER)).User.Sid)
            })();
            let _ = CloseHandle(token);
            result
        }
    }
    pub fn create_private_dir(dir: &Path) -> io::Result<()> {
        unsafe {
            let sid = current_user_id()?;
            let sddl = format!("O:{sid}D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)");
            let sddl = wide(OsStr::new(&sddl));
            let mut desc = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                1,
                &mut desc,
                None,
            )
            .map_err(err)?;
            let attrs = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: desc.0,
                bInheritHandle: false.into(),
            };
            let path = wide(dir.as_os_str());
            let created = CreateDirectoryW(PCWSTR(path.as_ptr()), Some(&attrs)).map_err(err);
            let _ = LocalFree(HLOCAL(desc.0));
            match created {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    let m = std::fs::symlink_metadata(dir)?;
                    if !m.is_dir() || m.file_attributes() & 0x400 != 0 {
                        return Err(not_ours(dir));
                    }
                    let mut owner = PSID::default();
                    let mut sd = PSECURITY_DESCRIPTOR::default();
                    let status = GetNamedSecurityInfoW(
                        PCWSTR(path.as_ptr()),
                        SE_FILE_OBJECT,
                        OWNER_SECURITY_INFORMATION,
                        Some(&mut owner),
                        None,
                        None,
                        None,
                        &mut sd,
                    );
                    if status.0 != 0 {
                        return Err(io::Error::from_raw_os_error(status.0 as i32));
                    }
                    let got = sid_string(owner);
                    let _ = LocalFree(HLOCAL(sd.0));
                    if got? == sid {
                        Ok(())
                    } else {
                        Err(not_ours(dir))
                    }
                }
                Err(e) => Err(e),
            }
        }
    }
}
#[cfg(windows)]
pub use win::{create_private_dir, current_user_id};

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
    };
    #[test]
    fn creates_private_and_refuses_unsafe_existing_paths() {
        let root =
            std::env::temp_dir().join(format!("wakfocus-private-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dir = root.join("private");
        create_private_dir(&dir).unwrap();
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        create_private_dir(&dir).unwrap();
        let link = root.join("link");
        symlink(&dir, &link).unwrap();
        assert_eq!(
            create_private_dir(&link).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
        assert_eq!(
            create_private_dir(&dir).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use std::{fs, process::Command};

    fn acl(path: &Path) -> String {
        let out = Command::new("icacls").arg(path).output().unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    #[test]
    fn only_the_player_can_modify_the_folder() {
        let dir = shared_dir().join(format!("WakFocus-test-{}", std::process::id()));
        create_private_dir(&dir).unwrap();
        create_private_dir(&dir).unwrap();
        let nested = dir.join("com");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("log4j.properties"), b"a=b").unwrap();
        let (own, inherited) = (acl(&dir), acl(&nested.join("log4j.properties")));
        // Two system accounts and the player, nobody else, on the folder and on what it contains.
        assert_eq!(own.matches(":(").count(), 3, "{own}");
        assert!(!own.contains("(I)"), "{own}");
        assert_eq!(inherited.matches(":(").count(), 3, "{inherited}");
        println!("{own}{inherited}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refuses_what_the_player_did_not_create() {
        // Owned by the system, and a plain file.
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        assert_eq!(
            create_private_dir(&system).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        let file = std::env::temp_dir().join(format!("wakfocus-file-{}", std::process::id()));
        fs::write(&file, b"x").unwrap();
        assert_eq!(
            create_private_dir(&file).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        fs::remove_file(file).unwrap();
    }
}
