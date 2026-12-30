use std::ffi::{CStr, CString, c_void};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use jni_sys::*;
use libloading::Library;

const HOST: &CStr = c"gravel/Host";
const OPTIONS: [&str; 4] = ["-Xrs", "-Xmx1G", "-Djline.terminal=off", "-Dfile.encoding=UTF-8"];
const LIBRARIES: [&str; 8] = [
    "jre/lib/amd64/server/libjvm.so",
    "jre/lib/aarch64/server/libjvm.so",
    "lib/amd64/server/libjvm.so",
    "lib/server/libjvm.so",
    "jre/bin/server/jvm.dll",
    "bin/server/jvm.dll",
    "jre/lib/server/libjvm.dylib",
    "lib/server/libjvm.dylib",
];

pub type Answer = extern "system" fn(*mut JNIEnv, jclass, jbyteArray) -> jbyteArray;
type Create = unsafe extern "system" fn(*mut *mut JavaVM, *mut *mut c_void, *mut c_void) -> jint;

pub struct Java {
    env: *mut JNIEnv,
    host: jclass,
    receive: jmethodID,
    _library: Library,
}

macro_rules! jni {
    ($env:expr, $name:ident $(, $arg:expr)*) => {
        (**$env).$name.unwrap()($env $(, $arg)*)
    };
}

fn installed() -> Vec<PathBuf> {
    let roots = [
        "/usr/lib/jvm",
        "/Library/Java/JavaVirtualMachines",
        "C:\\Program Files\\Java",
    ];
    let more = ["C:\\Program Files\\Eclipse Adoptium", "/opt/java"];
    let folders = roots.iter().chain(&more).filter_map(|root| std::fs::read_dir(root).ok()).flatten().flatten();
    let mut found: Vec<PathBuf> =
        folders.flat_map(|entry| [entry.path(), entry.path().join("Contents").join("Home")]).collect();
    found.sort_by_key(|path| {
        let name = path.to_string_lossy().into_owned();
        !(name.contains("java-8") || name.contains("jdk-8") || name.contains("1.8") || name.contains("jre-8"))
    });

    found
}

fn on_path() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let program = ["java", "java.exe"];
    let mut programs = std::env::split_paths(&path).flat_map(|folder| program.map(|name| folder.join(name)));
    let java = programs.find_map(|java| java.canonicalize().ok())?;

    Some(java.parent()?.parent()?.to_path_buf())
}

fn library_in(home: &Path) -> Option<PathBuf> {
    LIBRARIES.iter().map(|library| home.join(library)).find(|library| library.exists())
}

pub fn find(chosen: &str) -> Result<PathBuf, String> {
    if !chosen.is_empty() {
        return library_in(Path::new(chosen)).ok_or_else(|| format!("There is no Java in {chosen}"));
    }

    let homes = std::env::var_os("JAVA_HOME").map(PathBuf::from).into_iter();
    let found = homes.chain(installed()).chain(on_path()).find_map(|home| library_in(&home));

    found.ok_or_else(|| "Plugins need Java 8, but no Java was found. Install it or set java in gravel.toml".into())
}

#[cfg(unix)]
fn leave_small_signal_stack() {
    unsafe {
        let mut off: libc::stack_t = std::mem::zeroed();
        off.ss_flags = libc::SS_DISABLE;
        libc::sigaltstack(&off, null_mut());
    }
}

#[cfg(not(unix))]
fn leave_small_signal_stack() {}

impl Java {
    pub fn start(library: &Path, class_path: &str, answer: Answer) -> Result<Java, String> {
        leave_small_signal_stack();
        let fail = |error| format!("Could not start {}: {error}", library.display());
        let loaded = unsafe { Library::new(library) }.map_err(|error| fail(error.to_string()))?;
        let create: Create = unsafe { *loaded.get(b"JNI_CreateJavaVM\0").map_err(|error| fail(error.to_string()))? };
        let class_path = format!("-Djava.class.path={class_path}");
        let texts: Vec<CString> =
            OPTIONS.into_iter().chain([class_path.as_str()]).map(|text| CString::new(text).unwrap()).collect();
        let mut options: Vec<JavaVMOption> = texts
            .iter()
            .map(|text| JavaVMOption {
                optionString: text.as_ptr().cast_mut(),
                extraInfo: null_mut(),
            })
            .collect();
        let mut settings = JavaVMInitArgs {
            version: JNI_VERSION_1_8,
            nOptions: options.len() as jint,
            options: options.as_mut_ptr(),
            ignoreUnrecognized: JNI_TRUE,
        };
        let mut vm = null_mut();
        let mut env: *mut c_void = null_mut();
        let code = unsafe { create(&mut vm, &mut env, (&raw mut settings).cast()) };
        if code != JNI_OK {
            return Err(fail(format!("error {code}")));
        }

        unsafe { Java::link(loaded, env.cast(), answer) }
    }

    unsafe fn link(library: Library, env: *mut JNIEnv, answer: Answer) -> Result<Java, String> {
        unsafe {
            let host = jni!(env, FindClass, HOST.as_ptr());
            if host.is_null() {
                jni!(env, ExceptionDescribe);
                return Err("The plugin files are damaged, delete the libraries folder".into());
            }

            let native = JNINativeMethod {
                name: c"send".as_ptr().cast_mut(),
                signature: c"([B)[B".as_ptr().cast_mut(),
                fnPtr: answer as *mut c_void,
            };
            jni!(env, RegisterNatives, host, &native, 1);
            let receive = jni!(env, GetStaticMethodID, host, c"receive".as_ptr(), c"([B)[B".as_ptr());
            let host = jni!(env, NewGlobalRef, host);

            Ok(Java {
                env,
                host,
                receive,
                _library: library,
            })
        }
    }

    pub fn call(&self, request: &[u8]) -> Vec<u8> {
        unsafe {
            let request = write_bytes(self.env, request);
            let arg = jvalue { l: request };
            let ret = jni!(self.env, CallStaticObjectMethodA, self.host, self.receive, &arg);
            if jni!(self.env, ExceptionCheck) == JNI_TRUE {
                jni!(self.env, ExceptionDescribe);
                jni!(self.env, ExceptionClear);
            }

            let bytes = read_bytes(self.env, ret);
            jni!(self.env, DeleteLocalRef, request);
            jni!(self.env, DeleteLocalRef, ret);

            bytes
        }
    }
}

pub unsafe fn read_bytes(env: *mut JNIEnv, array: jbyteArray) -> Vec<u8> {
    if array.is_null() {
        return Vec::new();
    }

    unsafe {
        let len = jni!(env, GetArrayLength, array);
        let mut ret = vec![0u8; len as usize];
        jni!(env, GetByteArrayRegion, array, 0, len, ret.as_mut_ptr().cast());

        ret
    }
}

pub unsafe fn write_bytes(env: *mut JNIEnv, bytes: &[u8]) -> jbyteArray {
    unsafe {
        let ret = jni!(env, NewByteArray, bytes.len() as jsize);
        if !ret.is_null() {
            jni!(env, SetByteArrayRegion, ret, 0, bytes.len() as jsize, bytes.as_ptr().cast());
        }

        ret
    }
}

pub unsafe fn throw(env: *mut JNIEnv, message: &str) -> jbyteArray {
    let text = CString::new(message.replace('\0', " ")).unwrap();
    unsafe {
        let class = jni!(env, FindClass, c"java/lang/IllegalStateException".as_ptr());
        jni!(env, ThrowNew, class, text.as_ptr());
    }

    null::<_jobject>().cast_mut()
}
