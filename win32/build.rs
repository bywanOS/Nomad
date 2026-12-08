use std::process::Command;
fn b64decode(s:&str)->Vec<u8>{let mut v=Vec::new();let mut acc=0u32;let mut n=0;
 for c in s.bytes(){let d=match c{b'A'..=b'Z'=>(c-b'A') as u32,b'a'..=b'z'=>(c-b'a'+26) as u32,b'0'..=b'9'=>(c-b'0'+52) as u32,b'+'=>62,b'/'=>63,_=>continue};
  acc=(acc<<6)|d;n+=6;if n>=8{n-=8;v.push((acc>>n) as u8);}}v}
fn decode_file(b64:&str,out:&str){if std::path::Path::new(out).exists(){return;}
 if let Ok(s)=std::fs::read_to_string(b64){let _=std::fs::write(out,b64decode(&s));}}
fn main(){
 // Icon masks + ico ship as .b64 text; materialize binaries before compile.
 if let Ok(rd)=std::fs::read_dir("assets"){for e in rd.flatten(){let p=e.path();
  if p.extension().map(|x|x=="b64").unwrap_or(false){
   let out=p.with_extension("");decode_file(&p.to_string_lossy(),&out.to_string_lossy());}}}
 decode_file("installer/icon.ico.b64","installer/icon.ico");
 println!("cargo:rerun-if-changed=app.rc");
 println!("cargo:rerun-if-changed=installer/icon.ico");
 if std::env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){
  let out=std::env::var("OUT_DIR").unwrap();let res=format!("{out}/app_res.o");
  let status=Command::new("x86_64-w64-mingw32-windres").args(["app.rc","-O","coff","-o",&res]).status().expect("windres jalan");
  assert!(status.success(),"windres gagal");
  println!("cargo:rustc-link-arg={res}");}}
