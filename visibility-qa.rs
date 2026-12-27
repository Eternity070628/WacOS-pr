
#[cfg(test)]
mod windows_folder_visibility_qa {
    use super::*;

    #[test]
    fn genuine_windows_attributes_and_incomplete_enumeration() {
        let root = std::env::temp_dir().join(format!("WacOS-visibility-{}", std::process::id()));
        let user = root.join("User");
        let public = root.join("Public");
        let dirs = [user.to_str().unwrap().to_string(),public.to_str().unwrap().to_string()];
        let name = " Project105";
        let visible = user.join(name);
        let protected = public.join(name);
        std::fs::create_dir_all(&visible).unwrap();
        std::fs::create_dir_all(&protected).unwrap();
        let p = wz(protected.to_str().unwrap());
        let u = wz(visible.to_str().unwrap());
        assert!(!unsafe { PathIsNetworkPathW(pc(&p)).as_bool() });
        let dir = FILE_ATTRIBUTE_DIRECTORY.0;
        let initial = entradas_da_mesa(&dirs);
        assert_eq!(initial.len(), 2);
        assert!(initial.iter().all(|(_,n,a,_)| visibilidade_na_mesa(n,*a,false) == Some(false)));
        unsafe { SetFileAttributesW(pc(&p), FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM).unwrap(); }
        let after = entradas_da_mesa(&dirs);
        assert_eq!(after.len(), 2);
        let listed = dir;
        let full = atributos_da_pasta(listed, true, || unsafe { GetFileAttributesW(pc(&p)) });
        let ordinary = atributos_da_pasta(listed, true, || unsafe { GetFileAttributesW(pc(&u)) });
        println!("Windows metadata: listed={listed:#x}, protected={full:#x}, ordinary={ordinary:#x}");
        for show in [false, true] {
            assert_eq!(visibilidade_na_mesa(name,full,show),None);
            assert_eq!(visibilidade_na_mesa(name,ordinary,show),Some(false));
            assert_eq!(after.iter().filter(|(_,n,a,_)| visibilidade_na_mesa(n,*a,show).is_some()).map(|x|x.0).collect::<Vec<_>>(),[0]);
        }
        unsafe { SetFileAttributesW(pc(&p), FILE_ATTRIBUTE_NORMAL).unwrap(); }
        std::fs::remove_dir(&protected).unwrap();
        assert_eq!(atributos_da_pasta(dir,true,||unsafe { GetFileAttributesW(pc(&p)) }),dir);
        std::fs::remove_dir(&visible).unwrap();
        std::fs::remove_dir(&public).unwrap();
        std::fs::remove_dir(&user).unwrap();
        std::fs::remove_dir(&root).unwrap();
    }
}
