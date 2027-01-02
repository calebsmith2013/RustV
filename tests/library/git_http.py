# SPDX-License-Identifier: GPL-3.0-only
"""Drive the bundled Git transport directly, even on hosts using RustV smart HTTP."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading

BUILD = Path(__file__).resolve().parents[2] / "build"

# Use only the driver's declarations. This test intentionally bypasses
# the Linux transport selector to cover the pinned engine's callbacks.
CLONE = r"""
use std::ffi::{CString,CStr};
use std::ptr::null_mut;
use rustv_git::*;

use std::ffi::{c_char, c_int, c_void};

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct Span { start: isize, end: isize }

extern "C" {
    fn git_regexp_compile(p: *mut *mut c_void, pattern: *const c_char, flags: c_int) -> c_int;
    fn git_regexp_dispose(p: *mut *mut c_void);
    fn git_regexp_search(p: *const *mut c_void, input: *const c_char, n: usize, out: *mut Span) -> c_int;
    fn git_regexp_match(p: *const *mut c_void, input: *const c_char) -> c_int;
    fn rustv_git_wildmatch(pattern: *const c_char, text: *const c_char, flags: u32) -> c_int;
    fn git_pathspec_new(out: *mut *mut c_void, patterns: *const git_strarray) -> c_int;
    fn git_pathspec_matches_path(spec: *const c_void, flags: u32, path: *const c_char) -> c_int;
    fn git_pathspec_free(spec: *mut c_void);
    fn rustv_git_utf8_iterate(out: *mut u32, input: *const c_char, size: usize) -> c_int;
    fn rustv_git_utf8_char_length(input: *const c_char, size: usize) -> usize;
    fn rustv_git_utf8_valid_buf_length(input: *const c_char, size: usize) -> usize;
    fn rustv_git_encode_varint(out: *mut u8, size: usize, value: u64) -> c_int;
    fn rustv_git_index_field(input: *const u8, size: usize, width: *mut usize, suffix: *mut usize) -> u64;
    fn rustv_git_tsort(slots: *mut *mut c_void, count: usize,
                       cmp: unsafe extern "C" fn(*const c_void, *const c_void) -> c_int);
}

#[repr(C)]
struct Window { storage: *mut u8, input: *const u8, left: usize, mode: u32, status: u32 }
#[repr(C)]
struct StringBuf { data: *mut u8, capacity: usize, size: usize }

extern "C" {
    fn rustv_git_zstream_init(z: *mut Window, kind: c_int) -> c_int;
    fn rustv_git_zstream_free(z: *mut Window);
    fn rustv_git_zstream_reset(z: *mut Window);
    fn rustv_git_zstream_set_input(z: *mut Window, data: *const u8, len: usize) -> c_int;
    fn rustv_git_zstream_get_output_chunk(out: *mut u8, n: *mut usize, z: *mut Window) -> c_int;
    fn rustv_git_zstream_get_output(out: *mut u8, n: *mut usize, z: *mut Window) -> c_int;
    fn rustv_git_zstream_done(z: *const Window) -> bool;
    fn rustv_git_zstream_eos(z: *const Window) -> bool;
    fn rustv_git_zstream_suggest_output_len(z: *const Window) -> usize;
    fn rustv_git_zstream_deflatebuf(out: *mut StringBuf, data: *const u8, len: usize) -> c_int;
    fn rustv_git_zstream_inflatebuf(out: *mut StringBuf, data: *const u8, len: usize) -> c_int;
    fn rustv_git_str_dispose(out: *mut StringBuf);
}

extern "C" {
    fn rustv_git_delta_index_init(out: *mut *mut c_void, base: *const u8, size: usize) -> c_int;
    fn rustv_git_delta_index_size(index: *const c_void) -> usize;
    fn rustv_git_delta_index_free(index: *mut c_void);
    fn rustv_git_delta_create_from_index(out: *mut *mut u8, len: *mut usize, index: *const c_void,
                                          target: *const u8, size: usize, limit: usize) -> c_int;
    fn rustv_git_delta_read_header(from: *mut usize, to: *mut usize, patch: *const u8, size: usize) -> c_int;
    fn rustv_git_delta_apply(out: *mut *mut u8, len: *mut usize, base: *const u8, size: usize,
                             patch: *const u8, width: usize) -> c_int;
}

extern "C" {
    fn rustv_git_hashsig_create(out: *mut *mut c_void, data: *const u8, len: usize, flags: c_int) -> c_int;
    fn rustv_git_hashsig_create_fromfile(out: *mut *mut c_void, path: *const c_char, flags: c_int) -> c_int;
    fn rustv_git_hashsig_compare(a: *const c_void, b: *const c_void) -> c_int;
    fn rustv_git_hashsig_free(sig: *mut c_void);
}

unsafe fn check_similarity(dest: &CStr) {
    let path = format!("{}.samples",dest.to_str().unwrap());
    let name = CString::new(path.as_str()).unwrap();
    let sample = b"hello world\nred\nblue\ngreen\n";
    let spaces = b"  hello  world\r\nred\n blue\ngreen\n";
    let mut a = null_mut();
    let mut b = null_mut();
    assert_eq!(rustv_git_hashsig_create(&mut a,sample.as_ptr(),5,0),-6);
    assert_eq!(rustv_git_hashsig_create(&mut a,sample.as_ptr(),5,3),-1);
    assert!(a.is_null());
    std::fs::write(&path,spaces).unwrap();
    for (flags,score) in [(0,50),(1,100),(2,75)] {
        assert_eq!(rustv_git_hashsig_create(&mut a,sample.as_ptr(),sample.len(),flags),0);
        assert_eq!(rustv_git_hashsig_create_fromfile(&mut b,name.as_ptr(),flags),0);
        assert_eq!(rustv_git_hashsig_compare(a,b),score);
        rustv_git_hashsig_free(a);
        rustv_git_hashsig_free(b);
    }
    let mut many = b"x\n".repeat(2047);
    many.extend_from_slice(b"\n  tail\n");
    std::fs::write(&path,&many).unwrap();
    assert_eq!(rustv_git_hashsig_create_fromfile(&mut a,name.as_ptr(),2),0);
    assert_eq!(rustv_git_hashsig_create(&mut b,many.as_ptr(),many.len(),2),0);
    assert_eq!(rustv_git_hashsig_compare(a,b),100);
    rustv_git_hashsig_free(a);
    rustv_git_hashsig_free(b);
    rustv_git_hashsig_free(null_mut());
    std::fs::remove_file(&path).unwrap();
    assert!(rustv_git_hashsig_create_fromfile(&mut null_mut(),name.as_ptr(),4)<0);
}

unsafe fn check_delta() {
    let base: Vec<u8> = (0..155_000).map(|i| (i * 17 % 251) as u8).collect();
    let mut target = base.clone();
    target[70_000..70_400].fill(252);
    target.extend_from_slice(b"tail");
    let mut index = std::ptr::null_mut();
    assert_eq!(rustv_git_delta_index_init(&mut index,base.as_ptr(),0),0);
    assert!(index.is_null());
    assert_eq!(rustv_git_delta_index_init(&mut index,base.as_ptr(),base.len()),0);
    assert!(rustv_git_delta_index_size(index)>0);
    let (mut patch,mut width) = (std::ptr::null_mut(),0);
    assert_eq!(rustv_git_delta_create_from_index(&mut patch,&mut width,index,target.as_ptr(),target.len(),6),-6);
    assert!(patch.is_null() && width==0);
    assert_eq!(rustv_git_delta_create_from_index(&mut patch,&mut width,index,target.as_ptr(),target.len(),0),0);
    rustv_git_delta_index_free(index);
    assert!(width<512);
    let (mut from,mut to) = (0,0);
    assert_eq!(rustv_git_delta_read_header(&mut from,&mut to,patch,width),0);
    assert_eq!((from,to),(base.len(),target.len()));
    let (mut out,mut n) = (std::ptr::null_mut(),0);
    for (len,cut) in [(from-1,width),(from,width-1),(from,0)] {
        assert_eq!(rustv_git_delta_apply(&mut out,&mut n,base.as_ptr(),len,patch,cut),-1);
        assert!(out.is_null() && n==0);
    }
    assert_eq!(rustv_git_delta_apply(&mut out,&mut n,base.as_ptr(),from,patch,width),0);
    assert_eq!(std::slice::from_raw_parts(out,n),target);
    assert_eq!(*out.add(n),0);
    rustv_git_str_dispose(&mut StringBuf { data: out, capacity: n+1, size: n });
    rustv_git_str_dispose(&mut StringBuf { data: patch, capacity: width, size: width });
}

unsafe fn check_zstream() {
    let data: Vec<u8> = (0..98357).map(|i| ((i*7)^(i/3)) as u8).collect();
    let mut packed: StringBuf = std::mem::zeroed();
    assert_eq!(rustv_git_zstream_deflatebuf(&mut packed,data.as_ptr(),data.len()),0);
    let stream = std::slice::from_raw_parts(packed.data,packed.size);
    let mut decoded: StringBuf = std::mem::zeroed();
    for i in 1..=2 {
        assert_eq!(rustv_git_zstream_inflatebuf(&mut decoded,stream.as_ptr(),stream.len()),0);
        assert_eq!(decoded.size,i*data.len());
        assert_eq!(std::slice::from_raw_parts(decoded.data,decoded.size), data.repeat(i));
    }
    let mut zs: Window = std::mem::zeroed();
    assert_eq!(rustv_git_zstream_init(&mut zs,0),0);
    assert_eq!(rustv_git_zstream_suggest_output_len(&zs),8);
    let mut out = vec![0;data.len()+10];
    let mut pair = stream.repeat(2);
    let mut n=out.len();
    assert_eq!(rustv_git_zstream_set_input(&mut zs,pair.as_ptr(),pair.len()),0);
    assert_eq!(rustv_git_zstream_get_output_chunk(out.as_mut_ptr(),&mut n,&mut zs),0);
    assert_eq!(n,data.len());
    assert_eq!(&out[..n],&data);
    assert!(rustv_git_zstream_eos(&zs) && !rustv_git_zstream_done(&zs));
    assert_eq!(zs.left,stream.len());
    assert_eq!(rustv_git_zstream_get_output(out.as_mut_ptr(),&mut n,&mut zs),-1);
    rustv_git_zstream_reset(&mut zs);
    assert!(rustv_git_zstream_done(&zs));
    assert_eq!(rustv_git_zstream_set_input(&mut zs,stream.as_ptr(),stream.len()-1),0);
    n=out.len();
    assert_eq!(rustv_git_zstream_get_output(out.as_mut_ptr(),&mut n,&mut zs),-1);
    rustv_git_zstream_free(&mut zs);
    rustv_git_zstream_free(&mut zs);
    assert_eq!(rustv_git_zstream_inflatebuf(&mut decoded,pair.as_ptr(),pair.len()),-1);
    pair[0]=0;
    assert_eq!(rustv_git_zstream_inflatebuf(&mut decoded,pair.as_ptr(),pair.len()),-1);
    rustv_git_str_dispose(&mut decoded);
    rustv_git_str_dispose(&mut packed);
}

#[repr(C)]
struct Queue {
    capacity: usize,
    cmp: Option<unsafe extern "C" fn(*const c_void,*const c_void)->c_int>,
    slots: *mut *mut c_void,
    size: usize,
    flags: u32,
}
extern "C" {
    fn rustv_git_pqueue_init(q: *mut Queue, flags: u32, size: usize,
                             cmp: Option<unsafe extern "C" fn(*const c_void,*const c_void)->c_int>) -> c_int;
    fn rustv_git_pqueue_insert(q: *mut Queue, item: *mut c_void) -> c_int;
    fn rustv_git_pqueue_pop(q: *mut Queue) -> *mut c_void;
    fn rustv_git_vector_dispose(q: *mut Queue);
}

type VectorCompare = unsafe extern "C" fn(*const c_void,*const c_void)->c_int;
extern "C" {
    fn rustv_git_vector_init(v: *mut Queue, size: usize, cmp: Option<VectorCompare>) -> c_int;
    fn rustv_git_vector_insert(v: *mut Queue, item: *mut c_void) -> c_int;
    fn rustv_git_vector_bsearch2(pos: *mut usize, v: *mut Queue, cmp: Option<VectorCompare>,
                                 key: *const c_void) -> c_int;
    fn rustv_git_vector_insert_sorted(v: *mut Queue, item: *mut c_void,
        dup: Option<unsafe extern "C" fn(*mut *mut c_void,*mut c_void)->c_int>) -> c_int;
    fn rustv_git_vector_insert_null(v: *mut Queue, at: usize, count: usize) -> c_int;
    fn rustv_git_vector_remove_range(v: *mut Queue, at: usize, count: usize) -> c_int;
    fn rustv_git_vector_uniq(v: *mut Queue, release: Option<unsafe extern "C" fn(*mut c_void)>);
    fn rustv_git_vector_verify_sorted(v: *const Queue) -> c_int;
}

#[repr(C)]
struct Cursor {
    content: *const u8, content_len: usize, remain: *const u8, remain_len: usize,
    line: *const u8, line_len: usize, number: usize,
}
extern "C" {
    fn rustv_git_parse_ctx_init(ctx: *mut Cursor, data: *const u8, size: usize) -> c_int;
    fn rustv_git_parse_ctx_clear(ctx: *mut Cursor);
    fn rustv_git_parse_advance_line(ctx: *mut Cursor);
    fn rustv_git_parse_advance_chars(ctx: *mut Cursor, n: usize);
    fn rustv_git_parse_advance_expected(ctx: *mut Cursor, literal: *const u8, n: usize) -> c_int;
    fn rustv_git_parse_advance_ws(ctx: *mut Cursor) -> c_int;
    fn rustv_git_parse_advance_nl(ctx: *mut Cursor) -> c_int;
    fn rustv_git_parse_advance_digit(out: *mut i64, ctx: *mut Cursor, base: c_int) -> c_int;
    fn rustv_git_parse_advance_oid(out: *mut u8, ctx: *mut Cursor, kind: c_int) -> c_int;
    fn rustv_git_parse_peek(out: *mut u8, ctx: *const Cursor, flags: c_int) -> c_int;
    fn rustv_git_message_prettify(out: *mut StringBuf, data: *const c_char, strip: c_int, comment: c_char) -> c_int;
    fn rustv_git_buf_dispose(out: *mut StringBuf);
}

extern "C" {
    fn git_filter_lookup(name: *const c_char) -> *mut c_void;
    fn git_filter_list_new(out: *mut *mut c_void, repo: *mut git_repository, mode: c_int, flags: u32) -> c_int;
    fn git_filter_list_push(list: *mut c_void, filter: *mut c_void, payload: *mut c_void) -> c_int;
    fn git_filter_list_apply_to_buffer(out: *mut StringBuf, list: *mut c_void, data: *const u8, size: usize) -> c_int;
    fn git_filter_list_free(list: *mut c_void);
}

extern "C" {
    fn git_repository_config(out: *mut *mut c_void, repo: *mut git_repository) -> c_int;
    fn git_config_set_bool(config: *mut c_void, key: *const c_char, value: c_int) -> c_int;
    fn git_config_free(config: *mut c_void);
    fn git_repository__configmap_lookup_cache_clear(repo: *mut git_repository);
}

unsafe fn check_newlines(repo: *mut git_repository) {
    let mut config=null_mut();
    assert_eq!(git_repository_config(&mut config,repo),0);
    assert_eq!(git_config_set_bool(config,b"core.autocrlf\0".as_ptr().cast(),1),0);
    assert_eq!(git_config_set_bool(config,b"core.safecrlf\0".as_ptr().cast(),0),0);
    git_config_free(config);
    git_repository__configmap_lookup_cache_clear(repo);
    let filter=git_filter_lookup(b"crlf\0".as_ptr().cast());
    assert!(!filter.is_null());
    for mode in [1,0] {
        let mut list=null_mut();
        assert_eq!(git_filter_list_new(&mut list,repo,mode,0),0);
        assert_eq!(git_filter_list_push(list,filter,null_mut()),0);
        let mut out: StringBuf=std::mem::zeroed();
        for (lf,crlf) in [
            (b"one\ntwo\n" as &[u8],b"one\r\ntwo\r\n" as &[u8]),
            (b"\n\x1a",b"\r\n\x1a"),
            (b"a\n\0b",b"a\n\0b"),
            (b"a\rb\n",b"a\rb\n"),
        ] {
            let (before,expected)=if mode==1 { (crlf,lf) } else { (lf,crlf) };
            assert_eq!(git_filter_list_apply_to_buffer(&mut out,list,before.as_ptr(),before.len()),0);
            assert_eq!(std::slice::from_raw_parts(out.data,out.size),expected);
        }
        rustv_git_buf_dispose(&mut out);
        git_filter_list_free(list);
    }
}

unsafe fn check_ident(repo: *mut git_repository) {
    let filter=git_filter_lookup(b"ident\0".as_ptr().cast());
    assert!(!filter.is_null());
    for mode in [1,0] {
        let mut list=null_mut();
        assert_eq!(git_filter_list_new(&mut list,repo,mode,0),0);
        assert_eq!(git_filter_list_push(list,filter,null_mut()),0);
        let mut out: StringBuf=std::mem::zeroed();
        for (before,after) in [
            (b"x $Id: OLD $ $Id: two $" as &[u8],b"x $Id$ $Id: two $" as &[u8]),
            (b"$Id: old $\0",b"$Id: old $\0"),
            (b"\xfe\xff$Id: old $",b"\xfe\xff$Id: old $"),
            (b"$Id\nx$",b"$Id$"),
            (b"$Id",b"$Id"),
            (b"$It$",b"$Id$"),
        ] {
            assert_eq!(git_filter_list_apply_to_buffer(&mut out,list,before.as_ptr(),before.len()),0);
            let expected=if mode==1 { after } else { before };
            assert_eq!(std::slice::from_raw_parts(out.data,out.size),expected);
        }
        rustv_git_buf_dispose(&mut out);
        git_filter_list_free(list);
    }
}

#[repr(C)]
struct ObjectList { ids: *mut [u8;20], count: usize }
#[repr(C)]
struct ObjectStorage { ids: *mut [u8;20], count: usize, capacity: usize }
extern "C" {
    static rustv_git_oid__empty_tree_sha1: [u8;20];
    static rustv_git_oid__empty_blob_sha1: [u8;20];
    fn rustv_git_oid_fromstrn(out: *mut [u8;20], value: *const u8, count: usize) -> c_int;
    fn rustv_git_oid_nfmt(out: *mut u8, size: usize, oid: *const [u8;20]) -> c_int;
    fn rustv_git_oid_pathfmt(out: *mut u8, oid: *const [u8;20]) -> c_int;
    fn rustv_git_oid_tostr_s(oid: *const [u8;20]) -> *mut c_char;
    fn rustv_git_oid_ncmp(a: *const [u8;20], b: *const [u8;20], n: usize) -> c_int;
    fn rustv_git_oid_shorten_new(min: usize) -> *mut c_void;
    fn rustv_git_oid_shorten_add(set: *mut c_void, name: *const u8) -> c_int;
    fn rustv_git_oid_shorten_free(set: *mut c_void);
    fn rustv_git_oidarray__add(array: *mut ObjectStorage, id: *const [u8;20]) -> c_int;
    fn rustv_git_oidarray__remove(array: *mut ObjectStorage, id: *const [u8;20]) -> bool;
    fn rustv_git_oidarray__from_array(out: *mut ObjectList, array: *const ObjectStorage);
    fn rustv_git_oidarray__reverse(out: *mut ObjectList);
    fn rustv_git_oidarray_dispose(out: *mut ObjectList);
}

#[repr(C)]
struct StringArray { values: *mut *mut c_char, count: usize }
extern "C" {
    fn rustv_git_buf_set(out:*mut StringBuf, data:*const u8, n:usize) -> c_int;
    fn rustv_git_buf_tostr(out:*mut StringBuf, input:*mut StringBuf) -> c_int;
    fn rustv_git_buf_fromstr(out:*mut StringBuf, input:*mut StringBuf) -> c_int;
    fn rustv_git_buf_is_binary(out:*const StringBuf) -> c_int;
    fn rustv_git_buf_contains_nul(out:*const StringBuf) -> c_int;
    fn rustv_git_strarray_copy(out:*mut StringArray, src:*const StringArray) -> c_int;
    fn rustv_git_strarray_dispose(out:*mut StringArray);
    fn rustv_git_strlist_contains_key(entries:*mut *mut c_char, count:usize, key:*const u8, delimiter:c_char) -> bool;
    fn rustv_git_strlist_copy_with_null(out:*mut *mut *mut c_char, entries:*mut *mut c_char, count:usize) -> c_int;
    fn rustv_git_strlist_free_with_null(entries:*mut *mut c_char);
}
extern "C" {
    fn rustv_git_str_init(out:*mut StringBuf, cap:usize) -> c_int;
    fn rustv_git_str_sets(out:*mut StringBuf, data:*const u8) -> c_int;
    fn rustv_git_str_put(out:*mut StringBuf, data:*const u8, n:usize) -> c_int;
    fn rustv_git_str_splice(out:*mut StringBuf, start:usize, remove:usize, data:*const u8, n:usize) -> c_int;
    fn rustv_git_str_quote(out:*mut StringBuf) -> c_int;
    fn rustv_git_str_unquote(out:*mut StringBuf) -> c_int;
    fn rustv_git_str_join_n(out:*mut StringBuf, sep:c_char, n:c_int, ...) -> c_int;
    fn rustv_git_str_printf(out:*mut StringBuf, format:*const u8, ...) -> c_int;
    fn rustv_git_str_encode_base85(out:*mut StringBuf, bytes:*const u8, n:usize) -> c_int;
    fn rustv_git_str_decode_base85(out:*mut StringBuf, data:*const u8, n:usize, bytes:usize) -> c_int;
    fn rustv_git_str_decode_base64(out:*mut StringBuf, data:*const u8, n:usize) -> c_int;
}
#[repr(C)]
struct Trailer { key:*const c_char, value:*const c_char }
#[repr(C)]
struct TrailerArray { trailers:*mut Trailer, count:usize, block:*mut c_char }
extern "C" {
    fn rustv_git_message_trailers(out:*mut TrailerArray, msg:*const u8) -> c_int;
    fn rustv_git_message_trailer_array_free(out:*mut TrailerArray);
}
extern "C" {
    fn rustv_git_date_offset_parse(out:*mut i64, offset:*mut c_int, date:*const u8) -> c_int;
    fn rustv_git_date_parse(out:*mut i64, date:*const u8) -> c_int;
    fn rustv_git_date_rfc2822_fmt(out:*mut StringBuf, stamp:i64, offset:c_int) -> c_int;
}
#[repr(C)]
struct GitWhen { time:i64, offset:c_int, sign:c_char }
#[repr(C)]
struct Signature { name:*mut u8, email:*mut u8, when:GitWhen }
extern "C" {
    fn rustv_git_signature_new(out:*mut *mut Signature, name:*const u8, email:*const u8, time:i64, offset:c_int) -> c_int;
    fn rustv_git_signature_dup(out:*mut *mut Signature, src:*const Signature) -> c_int;
    fn rustv_git_signature_free(sig:*mut Signature);
    fn rustv_git_signature_from_buffer(out:*mut *mut Signature, line:*const u8) -> c_int;
    fn rustv_git_signature__writebuf(out:*mut StringBuf, header:*const u8, sig:*const Signature);
    fn rustv_git_signature__equal(a:*const Signature,b:*const Signature) -> bool;
}
#[repr(C)]
struct ConfigReader { path:*const u8, ctx:Cursor }
type ConfigEntry=unsafe extern "C" fn(*mut ConfigReader,*const u8,*const u8,*const u8,*const u8,usize,*mut c_void)->c_int;
extern "C" {
    fn rustv_git_config_parser_init(reader:*mut ConfigReader,path:*const u8,data:*const u8,size:usize)->c_int;
    fn rustv_git_config_parser_dispose(reader:*mut ConfigReader);
    fn rustv_git_config_parse(reader:*mut ConfigReader,section:*const c_void,entry:ConfigEntry,
        comment:*const c_void,end:*const c_void,payload:*mut c_void)->c_int;
}
unsafe fn check_allocations() {
    #[repr(C)]
    struct Allocator {
        allocate:unsafe extern "C" fn(usize,*const c_char,c_int)->*mut c_void,
        resize:unsafe extern "C" fn(*mut c_void,usize,*const c_char,c_int)->*mut c_void,
        free:unsafe extern "C" fn(*mut c_void),
    }
    extern "C" {
        static mut rustv_git__allocator: Allocator;
        fn rustv_git_allocator_global_init()->c_int;
        fn rustv_git__calloc(count:usize,width:usize)->*mut u8;
        fn rustv_git__mallocarray(count:usize,width:usize)->*mut u8;
        fn rustv_git__reallocarray(data:*mut u8,count:usize,width:usize)->*mut u8;
        fn rustv_git__strdup(data:*const u8)->*mut u8;
        fn rustv_git__strndup(data:*const u8,n:usize)->*mut u8;
        fn rustv_git__substrdup(data:*const u8,n:usize)->*mut u8;
    }
    assert_eq!(rustv_git_allocator_global_init(),0);
    let release=rustv_git__allocator.free;
    assert!(rustv_git__calloc(usize::MAX,2).is_null());
    assert!(rustv_git__mallocarray(2,usize::MAX).is_null());
    let block=rustv_git__calloc(29,3);
    assert!(!block.is_null());
    assert_eq!(std::slice::from_raw_parts(block,87),&[0;87]);
    *block=37;
    assert!(rustv_git__reallocarray(block,2,usize::MAX).is_null());
    let larger=rustv_git__reallocarray(block,32,4);
    assert!(!larger.is_null());
    assert_eq!(*larger,37);
    release(larger.cast());
    let src=b"a\xff\0bc\0";
    for (p,n) in [(rustv_git__strdup(src.as_ptr()),2),
                   (rustv_git__strndup(src.as_ptr(),1),1),
                   (rustv_git__strndup(src.as_ptr(),usize::MAX),2),
                   (rustv_git__substrdup(src.as_ptr(),5),5)] {
        assert!(!p.is_null());
        assert_eq!(std::slice::from_raw_parts(p,n),&src[..n]);
        assert_eq!(*p.add(n),0);
        release(p.cast());
    }
    assert!(rustv_git__substrdup(src.as_ptr(),usize::MAX).is_null());
}

unsafe fn check_pools() {
    #[repr(C)]
    struct Pool { pages:*mut c_void, item_size:usize, page_size:usize }
    extern "C" {
        fn rustv_git_pool_init(pool:*mut Pool,size:usize)->c_int;
        fn rustv_git_pool_clear(pool:*mut Pool);
        fn rustv_git_pool_swap(a:*mut Pool,b:*mut Pool);
        fn rustv_git_pool_malloc(pool:*mut Pool,count:usize)->*mut u8;
        fn rustv_git_pool_mallocz(pool:*mut Pool,count:usize)->*mut u8;
        fn rustv_git_pool_strdup(pool:*mut Pool,text:*const u8)->*mut u8;
        fn rustv_git_pool_strdup_safe(pool:*mut Pool,text:*const u8)->*mut u8;
        fn rustv_git_pool_strndup(pool:*mut Pool,text:*const u8,size:usize)->*mut u8;
        fn rustv_git_pool_strcat(pool:*mut Pool,a:*const u8,b:*const u8)->*mut u8;
        fn rustv_git_pool__open_pages(pool:*const Pool)->u32;
        fn rustv_git_pool__ptr_in_pool(pool:*const Pool,value:*const u8)->bool;
        fn rustv_git_signature__pdup(out:*mut *mut Signature,sig:*const Signature,pool:*mut Pool)->c_int;
    }
    let (mut bytes,mut records):(Pool,Pool)=std::mem::zeroed();
    assert_eq!(rustv_git_pool_init(&mut bytes,1),0);
    assert_eq!(rustv_git_pool_init(&mut records,9),0);
    assert!(bytes.page_size>0 && bytes.pages.is_null());
    let page=bytes.page_size;
    bytes.page_size=32;
    let first=rustv_git_pool_strdup(&mut bytes,b"first\0".as_ptr());
    assert!(!first.is_null());
    assert!(rustv_git_pool_strdup_safe(&mut bytes,std::ptr::null()).is_null());
    assert!(rustv_git_pool__ptr_in_pool(&bytes,first.add(31)));
    assert!(!rustv_git_pool__ptr_in_pool(&bytes,first.add(32)));
    let counted=rustv_git_pool_strndup(&mut bytes,b"a\0z".as_ptr(),3);
    assert_eq!(std::slice::from_raw_parts(counted,4),b"a\0z\0");
    let name=rustv_git_pool_strcat(&mut bytes,first,b" last\0".as_ptr());
    assert_eq!(CStr::from_ptr(name.cast()).to_bytes(),b"first last");
    assert_eq!(rustv_git_pool__open_pages(&bytes),1);
    let large=rustv_git_pool_malloc(&mut bytes,page);
    assert!(rustv_git_pool__ptr_in_pool(&bytes,large));
    assert_eq!(bytes.page_size,32);
    assert_eq!(rustv_git_pool__open_pages(&bytes),2);
    let slot=rustv_git_pool_mallocz(&mut records,2);
    assert_eq!(std::slice::from_raw_parts(slot,32),&[0;32]);
    assert_eq!(rustv_git_pool_malloc(&mut records,1),slot.add(32));
    assert!(rustv_git_pool_mallocz(&mut records,usize::MAX).is_null());
    assert!(rustv_git_pool_malloc(&mut bytes,usize::MAX).is_null());
    assert!(rustv_git_pool_strndup(&mut bytes,first,usize::MAX).is_null());
    assert_eq!(rustv_git_pool__open_pages(&records),1);
    rustv_git_pool_swap(&mut bytes,&mut records);
    assert!(!rustv_git_pool__ptr_in_pool(&bytes,name));
    assert!(rustv_git_pool__ptr_in_pool(&records,name));
    assert_eq!(CStr::from_ptr(first.cast()).to_bytes(),b"first");
    let (mut sig,mut copied)=(null_mut(),null_mut());
    assert_eq!(rustv_git_signature_new(&mut sig,name,first,99,-60),0);
    assert_eq!(rustv_git_signature__pdup(&mut copied,sig,&mut records),0);
    assert!(rustv_git_signature__equal(copied,sig));
    rustv_git_signature_free(sig);
    assert!(rustv_git_pool__ptr_in_pool(&records,copied.cast()));
    assert!(rustv_git_pool__ptr_in_pool(&records,(*copied).name));
    rustv_git_pool_clear(&mut records);
    assert_eq!(rustv_git_pool__open_pages(&records),0);
    assert_eq!(records.item_size,1);
    assert!(!rustv_git_pool_malloc(&mut records,1).is_null());
    rustv_git_pool_clear(&mut records);
    rustv_git_pool_clear(&mut bytes);
}

unsafe fn check_mailmap(repo:*mut git_repository, dest:&CStr) {
    extern "C" {
        fn rustv_git_mailmap_from_buffer(out:*mut *mut c_void, data:*const u8, size:usize) -> c_int;
        fn rustv_git_mailmap_from_repository(out:*mut *mut c_void, repo:*mut git_repository) -> c_int;
        fn rustv_git_mailmap_free(map:*mut c_void);
        fn rustv_git_mailmap_add_entry(map:*mut c_void,name:*const u8,address:*const u8,
            alias:*const u8,email:*const u8) -> c_int;
        fn rustv_git_mailmap_entry_lookup(map:*const c_void,name:*const u8,email:*const u8) -> *const c_void;
        fn rustv_git_mailmap_resolve(name:*mut *const u8,email:*mut *const u8,map:*const c_void,
            author:*const u8,source:*const u8) -> c_int;
        fn rustv_git_mailmap_resolve_signature(out:*mut *mut Signature,map:*const c_void,sig:*const Signature) -> c_int;
        fn git_config_set_string(config:*mut c_void,key:*const c_char,value:*const c_char) -> c_int;
    }
    let path=std::path::Path::new(dest.to_str().unwrap());
    let old=b"old\0".as_ptr();
    let check=|map:*mut c_void, input:&[u8], expect:&[u8], mail:&[u8]| {
        let mut a=std::ptr::null();
        let mut b=std::ptr::null();
        assert_eq!(rustv_git_mailmap_resolve(&mut a,&mut b,map,input.as_ptr(),old),0);
        assert_eq!(CStr::from_ptr(a.cast()).to_bytes(),expect);
        assert_eq!(CStr::from_ptr(b.cast()).to_bytes(),mail);
    };
    let mut map=null_mut();
    let lines=b"Fallback <old>\nBad\nFirst <1> Old <old> # comment\r\nN\xff <2> Old <old>";
    assert_eq!(rustv_git_mailmap_from_buffer(&mut map,lines.as_ptr(),lines.len()),0);
    check(map,b"Old\0",b"N\xff",b"2");
    check(map,b"OLD\0",b"Fallback",b"old");
    assert_eq!(rustv_git_mailmap_entry_lookup(map,std::ptr::null(),old),
               rustv_git_mailmap_entry_lookup(map,b"Old\0".as_ptr(),old));
    assert_eq!(rustv_git_mailmap_add_entry(map,b"Last\0".as_ptr(),std::ptr::null(),b"Old\0".as_ptr(),old),0);
    check(map,b"Old\0",b"Last",b"old");
    rustv_git_mailmap_free(map);
    assert!(rustv_git_mailmap_from_buffer(&mut map,b"x\0y".as_ptr(),3)<0 && map.is_null());

    assert!(rustv_git_mailmap_from_buffer(&mut map,b"X <>".as_ptr(),4)<0 && map.is_null());
    std::fs::write(path.join(".mailmap"),b"Work <old>\nWork <x> Old <old>\n").unwrap();
    let mut cfg=null_mut();
    assert_eq!(git_repository_config(&mut cfg,repo),0);
    assert_eq!(git_config_set_string(cfg,b"mailmap.blob\0".as_ptr().cast(),b"HEAD:.mailmap\0".as_ptr().cast()),0);
    assert_eq!(git_config_set_string(cfg,b"mailmap.file\0".as_ptr().cast(),b"extra\0".as_ptr().cast()),0);
    git_config_free(cfg);
    std::fs::write(path.join("extra"),b"Extra <old>\n").unwrap();
    assert_eq!(rustv_git_mailmap_from_repository(&mut map,repo),0);
    check(map,b"Old\0",b"Blob",b"new");
    check(map,b"Other\0",b"Extra",b"old");
    let (mut a,mut b)=(null_mut(),null_mut());
    assert_eq!(rustv_git_signature_from_buffer(&mut a,b"Old <old> -1 -0000\0".as_ptr()),0);
    assert_eq!(rustv_git_mailmap_resolve_signature(&mut b,map,a),0);
    rustv_git_mailmap_free(map);
    rustv_git_signature_free(a);
    assert_eq!(CStr::from_ptr((*b).name.cast()).to_bytes(),b"Blob");
    assert_eq!(CStr::from_ptr((*b).email.cast()).to_bytes(),b"new");
    assert_eq!(((*b).when.time,(*b).when.offset,(*b).when.sign),(-1,0,45));
    rustv_git_signature_free(b);
}

unsafe fn check_refspecs() {
    #[repr(C)]
    struct Spec { original: *mut u8, source: *mut u8, target: *mut u8, flags: u8 }
    extern "C" {
        fn rustv_git_refspec_parse(out: *mut *mut Spec, input: *const u8, fetch: c_int) -> c_int;
        fn rustv_git_refspec_free(raw: *mut Spec);
        fn rustv_git_refspec_src(raw: *const Spec) -> *const u8;
        fn rustv_git_refspec_dst(raw: *const Spec) -> *const u8;
        fn rustv_git_refspec_string(raw: *const Spec) -> *const u8;
        fn rustv_git_refspec_force(raw: *const Spec) -> c_int;
        fn rustv_git_refspec_direction(raw: *const Spec) -> c_int;
        fn rustv_git_refspec_src_matches(raw: *const Spec, name: *const u8) -> c_int;
        fn rustv_git_refspec_src_matches_negative(raw: *const Spec, name: *const u8) -> c_int;
        fn rustv_git_refspec_dst_matches(raw: *const Spec, name: *const u8) -> c_int;
        fn rustv_git_refspec_is_negative(raw: *const Spec) -> c_int;
        fn rustv_git_refspec_is_wildcard(raw: *const Spec) -> c_int;
        fn rustv_git_refspec_transform(out: *mut StringBuf, raw: *const Spec, name: *const u8) -> c_int;
        fn rustv_git_refspec_rtransform(out: *mut StringBuf, raw: *const Spec, name: *const u8) -> c_int;
        fn rustv_git_refspec__serialize(out: *mut StringBuf, raw: *const Spec) -> c_int;
        fn rustv_git_refspec__dwim_one(out: *mut Queue, raw: *const Spec, refs: *const Queue) -> c_int;
    }
    let mut spec = null_mut();
    let mut out: StringBuf = std::mem::zeroed();
    let input = b"+refs/heads/p*end:refs/remotes/o/h*x\0";
    let source = b"refs/heads/pab/\xffend\0";
    let dest = b"refs/remotes/o/hab/\xffx\0";
    let value = |p: *const u8| CStr::from_ptr(p.cast()).to_bytes();
    assert_eq!(rustv_git_refspec_parse(&mut spec,input.as_ptr(),1),0);
    assert_eq!(value(rustv_git_refspec_string(spec)),&input[..input.len()-1]);
    assert_eq!(value(rustv_git_refspec_src(spec)),b"refs/heads/p*end");
    assert_eq!(value(rustv_git_refspec_dst(spec)),b"refs/remotes/o/h*x");
    assert_eq!(rustv_git_refspec_force(spec),1);
    assert_eq!(rustv_git_refspec_direction(spec),0);
    assert_eq!(rustv_git_refspec_src_matches(spec,source.as_ptr()),1);
    assert_eq!(rustv_git_refspec_dst_matches(spec,dest.as_ptr()),1);
    assert_eq!(rustv_git_refspec_is_wildcard(spec),0);
    assert_eq!(rustv_git_refspec__serialize(&mut out,spec),1);
    assert_eq!(value(out.data),&input[..input.len()-1]);
    assert_eq!(rustv_git_refspec_transform(&mut out,spec,source.as_ptr()),0);
    assert_eq!(value(out.data),&dest[..dest.len()-1]);
    assert_eq!(rustv_git_refspec_rtransform(&mut out,spec,dest.as_ptr()),0);
    assert_eq!(value(out.data),&source[..source.len()-1]);
    assert_eq!(rustv_git_refspec_transform(&mut out,spec,dest.as_ptr()),-1);
    assert_eq!(out.size,0);
    rustv_git_buf_dispose(&mut out);
    rustv_git_refspec_free(spec);
    assert_eq!(rustv_git_refspec_parse(&mut spec,b"^refs/heads/*\0".as_ptr(),1),0);
    assert_eq!(rustv_git_refspec_is_negative(spec),1);
    assert_eq!(rustv_git_refspec_is_wildcard(spec),1);
    assert!(rustv_git_refspec_dst(spec).is_null());
    assert_eq!(rustv_git_refspec_src_matches_negative(spec,source.as_ptr()),1);
    rustv_git_refspec_free(spec);
    spec=null_mut();
    assert_eq!(rustv_git_refspec_parse(&mut spec,b"foo*:bar\0".as_ptr(),1),-1);
    assert!(spec.is_null());
    assert_eq!(rustv_git_refspec_parse(&mut spec,b"HEAD~1:remotes/o/x\0".as_ptr(),0),0);
    assert_eq!(rustv_git_refspec_direction(spec),1);
    let mut refs: Queue=std::mem::zeroed();
    let mut result: Queue=std::mem::zeroed();
    assert_eq!(rustv_git_vector_init(&mut refs,0,None),0);
    assert_eq!(rustv_git_vector_init(&mut result,0,None),0);
    assert_eq!(rustv_git_refspec__dwim_one(&mut result,spec,&refs),0);
    assert_eq!(result.size,1);
    let expanded=(*result.slots).cast::<Spec>();
    assert_eq!(value(rustv_git_refspec_dst(expanded)),b"refs/remotes/o/x");
    assert_eq!(value(rustv_git_refspec_src(expanded)),b"HEAD~1");
    rustv_git_refspec_free(expanded);
    rustv_git_refspec_free(spec);
    rustv_git_vector_dispose(&mut refs);
    rustv_git_vector_dispose(&mut result);
}

unsafe fn check_config_parser() {
    unsafe extern "C" fn entry(reader:*mut ConfigReader,section:*const u8,key:*const u8,value:*const u8,
        start:*const u8,size:usize,payload:*mut c_void)->c_int {
        let records=&mut *payload.cast::<Vec<(usize,Vec<u8>,Vec<u8>,Option<Vec<u8>>,Vec<u8>)>>();
        let copy=|p:*const u8| std::ffi::CStr::from_ptr(p.cast()).to_bytes().to_vec();
        records.push(((*reader).ctx.number,copy(section),copy(key),(!value.is_null()).then(||copy(value)),
            std::slice::from_raw_parts(start,size).to_vec()));
        0
    }
    let input=b"\xef\xbb\xbf[ReMote \"M\\\"e\"] MiXeD = \"#\"\\\n; empty\n\tmore\\t\xff\nbare\nempty=\n";
    let mut reader:ConfigReader=std::mem::zeroed();
    let mut records:Vec<(usize,Vec<u8>,Vec<u8>,Option<Vec<u8>>,Vec<u8>)>=Vec::new();
    assert_eq!(rustv_git_config_parser_init(&mut reader,b"test\0".as_ptr(),input.as_ptr(),input.len()),0);
    assert_eq!(rustv_git_config_parse(&mut reader,null_mut(),entry,null_mut(),null_mut(),std::ptr::addr_of_mut!(records).cast()),0);
    assert_eq!(reader.ctx.remain_len,0);
    assert_eq!(records.len(),3);
    assert_eq!(records[0],(3,b"remote.M\"e".to_vec(),b"MiXeD".to_vec(),Some(b"#\tmore\t\xff".to_vec()),
        b" MiXeD = \"#\"\\\n; empty\n\tmore\\t\xff\n".to_vec()));
    assert_eq!(records[1].3,None);
    assert_eq!(records[2].3,Some(Vec::new()));
    rustv_git_config_parser_dispose(&mut reader);
}

unsafe fn check_signatures() {
    let (mut a,mut b)=(null_mut(),null_mut());
    let mut out:StringBuf=std::mem::zeroed();
    assert_eq!(rustv_git_str_init(&mut out,0),0);
    assert_eq!(rustv_git_signature_from_buffer(&mut a,b"N\xff <x> -1 -0000\0".as_ptr()),0);
    assert_eq!(rustv_git_signature_dup(&mut b,a),0);
    assert!(rustv_git_signature__equal(a,b));
    assert_ne!((*a).name,(*b).name);
    (*a).when.sign=43;
    assert!(!rustv_git_signature__equal(a,b));
    rustv_git_signature_free(a);
    rustv_git_signature__writebuf(&mut out,b"author \0".as_ptr(),b);
    rustv_git_signature_free(b);
    assert_eq!(std::slice::from_raw_parts(out.data,out.size),b"author N\xff <x> 4294967295 -0000\n");
    rustv_git_str_dispose(&mut out);
    assert_eq!(rustv_git_signature_from_buffer(&mut a,b"A <a> 9223372036854775808\0".as_ptr()),-21);
    assert!(a.is_null());
    assert_eq!(rustv_git_signature_new(&mut a,b"N \0".as_ptr(),b":x;\0".as_ptr(),3,-90),0);
    assert_eq!(((*a).when.time,(*a).when.offset,(*a).when.sign),(3,-90,45));
    rustv_git_signature__writebuf(&mut out,std::ptr::null(),a);
    rustv_git_signature_free(a);
    assert_eq!(std::slice::from_raw_parts(out.data,out.size),b"N <x> 3 -0130\n");
    rustv_git_str_dispose(&mut out);
}

unsafe fn check_dates() {
    let mut stamp=0;
    let mut offset=-999;
    assert_eq!(rustv_git_date_offset_parse(&mut stamp,&mut offset,b"@7 -0330\0".as_ptr()),0);
    assert_eq!((stamp,offset),(7,-210));
    assert_eq!(rustv_git_date_parse(&mut stamp,b"Thu, 1 Jan 1970 12:00 PM PST\0".as_ptr()),0);
    assert_eq!(stamp,72000);
    assert_eq!(rustv_git_date_parse(&mut stamp,b"unknown\0".as_ptr()),-1);
    assert_eq!(rustv_git_date_offset_parse(&mut stamp,&mut offset,b"never\0".as_ptr()),0);
    // Some CRTs cannot round-trip the epoch through a pre-1970 local date.
    // Relative expressions leave the caller's existing offset untouched.
    assert_eq!(offset,-210);
    let mut out:StringBuf=std::mem::zeroed();
    assert_eq!(rustv_git_str_init(&mut out,0),0);
    assert_eq!(rustv_git_str_sets(&mut out,b"Date: \0".as_ptr()),0);
    assert_eq!(rustv_git_date_rfc2822_fmt(&mut out,0,330),0);
    assert_eq!(std::slice::from_raw_parts(out.data,out.size),b"Date: Thu, 1 Jan 1970 05:30:00 +0530");
    assert_eq!(*out.data.add(out.size),0);
    rustv_git_str_dispose(&mut out);
}

unsafe fn check_trailers() {
    let mut parsed:TrailerArray=std::mem::zeroed();
    let mut input=b"Subject\n\nTag: one\n continued\nTag \t:\ttwo\xff\n# note\n--- a\nTag: patch\n\0".to_vec();
    assert_eq!(rustv_git_message_trailers(&mut parsed,input.as_ptr()),0);
    input.fill(0);
    assert_eq!(parsed.count,2);
    let rows=std::slice::from_raw_parts(parsed.trailers,parsed.count);
    for row in rows { assert_eq!(CStr::from_ptr(row.key).to_bytes(),b"Tag"); }
    assert_eq!(CStr::from_ptr(rows[0].value).to_bytes(),b"one\n continued");
    assert_eq!(CStr::from_ptr(rows[1].value).to_bytes(),b"two\xff");
    rustv_git_message_trailer_array_free(&mut parsed);
    assert_eq!(rustv_git_message_trailers(&mut parsed,b"Title: only\n\0".as_ptr()),0);
    assert_eq!(parsed.count,0);
    assert!(!parsed.block.is_null());
    rustv_git_message_trailer_array_free(&mut parsed);
}

unsafe fn check_strings() {
    let mut out:StringBuf=std::mem::zeroed();
    let mut other:StringBuf=std::mem::zeroed();
    let bytes=|s:&StringBuf| {
        assert!(s.capacity>s.size);
        assert_eq!(*s.data.add(s.size),0);
        std::slice::from_raw_parts(s.data,s.size)
    };
    assert_eq!(rustv_git_str_init(&mut out,0),0);
    assert_eq!(rustv_git_str_init(&mut other,0),0);
    assert_eq!(rustv_git_str_sets(&mut out,b"root\0".as_ptr()),0);
    assert_eq!(rustv_git_str_join_n(&mut out,b'/' as c_char,3,b"//src\0".as_ptr(),
                                   out.data.add(1),b"/paths\0".as_ptr()),0);
    assert_eq!(bytes(&out),b"root/src/oot/paths");
    assert_eq!(rustv_git_str_printf(&mut out,b"-%060u\0".as_ptr(),47u32),0);
    assert_eq!(bytes(&out),format!("root/src/oot/paths-{:060}",47).as_bytes());
    let path=b"!\0\n\xff\"\\tail";
    assert_eq!(rustv_git_str_sets(&mut out,std::ptr::null()),0);
    assert_eq!(rustv_git_str_put(&mut out,path.as_ptr(),path.len()),0);
    assert_eq!(rustv_git_str_quote(&mut out),0);
    assert_eq!(bytes(&out),b"\"!\\000\\n\\377\\\"\\\\tail\"");
    assert_eq!(rustv_git_str_unquote(&mut out),0);
    assert_eq!(bytes(&out),path);
    let raw:Vec<u8>=(0..=255).collect();
    assert_eq!(rustv_git_str_splice(&mut out,1,2,raw.as_ptr(),raw.len()),0);
    assert_eq!(bytes(&out),[&path[..1],&raw[..],&path[3..]].concat());
    assert_eq!(rustv_git_str_encode_base85(&mut other,out.data,out.size),0);
    let size=out.size;
    assert_eq!(rustv_git_str_decode_base85(&mut out,other.data,other.size,size),0);
    assert_eq!(bytes(&out)[..size],bytes(&out)[size..]);
    assert_eq!(rustv_git_str_decode_base85(&mut out,b"~~~~~".as_ptr(),5,4),-1);
    assert_eq!(out.size,2*size);
    assert_eq!(rustv_git_str_decode_base64(&mut out,b"YQ==".as_ptr(),4),0);
    assert_eq!(&bytes(&out)[2*size..],b"a\0\0");
    rustv_git_str_dispose(&mut out);
    rustv_git_str_dispose(&mut other);
}

unsafe fn check_buffers() {
    let mut out:StringBuf=std::mem::zeroed();
    let mut temp:StringBuf=std::mem::zeroed();
    assert_eq!(rustv_git_buf_set(&mut out,b"x\0y".as_ptr(),3),0);
    assert_eq!(rustv_git_buf_contains_nul(&out),1);
    assert_eq!(rustv_git_buf_is_binary(&out),1);
    let original=out.data;
    assert_eq!(rustv_git_buf_tostr(&mut temp,&mut out),0);
    assert_eq!(out.capacity,0);
    assert_eq!((temp.data,temp.size,*temp.data),(original,0,0));
    assert_eq!(rustv_git_buf_set(&mut temp,b"letters".as_ptr(),7),0);
    assert_eq!(rustv_git_buf_fromstr(&mut out,&mut temp),0);
    assert_eq!(rustv_git_buf_is_binary(&out),0);
    assert_eq!(rustv_git_buf_set(&mut out,out.data.add(2),5),0);
    assert_eq!(std::slice::from_raw_parts(out.data,6),b"tters\0");
    rustv_git_buf_dispose(&mut out);
    rustv_git_buf_dispose(&mut temp);
    let mut items=[b"abc\0".as_ptr().cast_mut().cast(),null_mut(),b"file\0".as_ptr().cast_mut().cast()];
    let input=StringArray { values:items.as_mut_ptr(),count:3 };
    let mut copy:StringArray=std::mem::zeroed();
    assert_eq!(rustv_git_strarray_copy(&mut copy,&input),0);
    assert_eq!(copy.count,2);
    assert_ne!(*copy.values,items[0]);
    assert!(rustv_git_strlist_contains_key(copy.values,copy.count,b"file=1\0".as_ptr(),61));
    let mut more=null_mut();
    assert_eq!(rustv_git_strlist_copy_with_null(&mut more,copy.values,copy.count),0);
    rustv_git_strarray_dispose(&mut copy);
    assert_eq!((copy.values,copy.count),(null_mut(),0));
    assert!((*more.add(2)).is_null());
    assert_eq!(CStr::from_ptr(*more.add(1)).to_bytes(),b"file");
    rustv_git_strlist_free_with_null(more);
}

unsafe fn check_objects() {
    let tree=b"4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    let empty=b"e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";
    let mut id=[0xff;20];
    assert_eq!(rustv_git_oid_fromstrn(&mut id,tree.as_ptr(),3),0);
    assert_eq!(&id[..3],&[0x4b,0x80,0]);
    assert_eq!(rustv_git_oid_ncmp(&id,&rustv_git_oid__empty_tree_sha1,3),0);
    assert_eq!(rustv_git_oid_ncmp(&id,&rustv_git_oid__empty_tree_sha1,4),1);
    let mut out=[0xff;44];
    assert_eq!(rustv_git_oid_nfmt(out.as_mut_ptr(),43,&rustv_git_oid__empty_tree_sha1),0);
    assert_eq!(&out[..40],tree);
    assert_eq!(&out[40..],&[0,0,0,255]);
    assert_eq!(rustv_git_oid_pathfmt(out.as_mut_ptr(),&rustv_git_oid__empty_blob_sha1),0);
    assert_eq!(&out[..3],b"e6/");
    assert_eq!(&out[3..41],&empty[2..]);
    let local=rustv_git_oid_tostr_s(&rustv_git_oid__empty_tree_sha1);
    std::thread::spawn(move || {
        let ptr=rustv_git_oid_tostr_s(&rustv_git_oid__empty_blob_sha1);
        assert_eq!(CStr::from_ptr(ptr).to_bytes(),empty);
    }).join().unwrap();
    assert_eq!(CStr::from_ptr(local).to_bytes(),tree);
    let set=rustv_git_oid_shorten_new(4);
    assert!(!set.is_null());
    let mut key=*tree;
    assert_eq!(rustv_git_oid_shorten_add(set,key.as_ptr()),4);
    key[38]=b'f';
    assert_eq!(rustv_git_oid_shorten_add(set,key.as_ptr()),39);
    assert_eq!(rustv_git_oid_shorten_add(set,tree.as_ptr()),41);
    rustv_git_oid_shorten_free(set);
    let mut array: ObjectStorage=std::mem::zeroed();
    for first in 0..25 {
        id[0]=first;
        assert_eq!(rustv_git_oidarray__add(&mut array,&id),0);
        assert_eq!(rustv_git_oidarray__add(&mut array,&id),0);
    }
    assert_eq!(array.count,25);
    assert!(rustv_git_oidarray__remove(&mut array,&id));
    assert!(!rustv_git_oidarray__remove(&mut array,&id));
    let mut list: ObjectList=std::mem::zeroed();
    rustv_git_oidarray__from_array(&mut list,&array);
    rustv_git_oidarray__reverse(&mut list);
    assert_eq!(list.count,24);
    assert_eq!((*list.ids)[0],23);
    rustv_git_oidarray_dispose(&mut list);
}

unsafe fn check_lines() {
    let input=b"From \t0x1F\r\n0123456789abcdef0123456789ABCDEF01234567\0\n9223372036854775808";
    let mut c: Cursor=std::mem::zeroed();
    assert_eq!(rustv_git_parse_ctx_init(&mut c,input.as_ptr(),input.len()),0);
    assert_eq!((c.line_len,c.number),(12,1));
    assert_eq!(rustv_git_parse_advance_expected(&mut c,b"Fromx".as_ptr(),5),-1);
    assert_eq!(rustv_git_parse_advance_expected(&mut c,b"From".as_ptr(),4),0);
    let mut ch=0;
    assert_eq!(rustv_git_parse_peek(&mut ch,&c,1),0);
    assert_eq!((ch,c.line_len),(b'0',8));
    assert_eq!(rustv_git_parse_advance_ws(&mut c),0);
    let mut number=-1;
    assert_eq!(rustv_git_parse_advance_digit(&mut number,&mut c,0),0);
    assert_eq!(number,31);
    assert_eq!(rustv_git_parse_advance_nl(&mut c),-1);
    assert_eq!(rustv_git_parse_advance_ws(&mut c),0);
    assert_eq!(rustv_git_parse_advance_nl(&mut c),0);
    assert_eq!((c.remain,c.remain_len,c.line_len,c.number),(input.as_ptr(),input.len()-12,42,2));
    let mut oid=[0u8;20];
    assert_eq!(rustv_git_parse_advance_oid(oid.as_mut_ptr(),&mut c,1),0);
    assert_eq!(&oid[..8],&[1,35,69,103,137,171,205,239]);
    assert_eq!(rustv_git_parse_peek(&mut ch,&c,0),0);
    assert_eq!(ch,0);
    rustv_git_parse_advance_chars(&mut c,1);
    assert_eq!(rustv_git_parse_advance_nl(&mut c),0);
    assert_eq!(rustv_git_parse_advance_digit(&mut number,&mut c,10),-1);
    assert_eq!((number,c.line_len,c.number),(31,19,3));
    rustv_git_parse_advance_line(&mut c);
    assert_eq!((c.remain_len,c.line_len,c.number),(0,0,4));
    rustv_git_parse_ctx_clear(&mut c);
    assert!(c.line.is_null() && c.number==0);
    let mut out: StringBuf=std::mem::zeroed();
    let message=b"\n# x\none \t\n \r\n#m\n\n #two\xff\r\n\t\n\0ignored";
    for strip in [1,0,1] {
        assert_eq!(rustv_git_message_prettify(&mut out,message.as_ptr().cast(),strip,35),0);
        let expected: &[u8]=if strip==1 { b"one\n\n #two\xff\n" } else { b"# x\none\n\n#m\n\n #two\xff\n" };
        assert_eq!(std::slice::from_raw_parts(out.data,out.size),expected);
        assert_eq!(*out.data.add(out.size),0);
    }
    rustv_git_buf_dispose(&mut out);
}

unsafe fn check_vectors() {
    unsafe extern "C" fn reject(_: *mut *mut c_void,_: *mut c_void) -> c_int { -12 }
    let mut v: Queue = std::mem::zeroed();
    assert_eq!(rustv_git_vector_init(&mut v,0,Some(compare_key)),0);
    let mut rows: Vec<_> = (0..301).rev().map(|i: usize| (((i*59)%101) as u32,i)).collect();
    for x in &mut rows {
        assert_eq!(rustv_git_vector_insert(&mut v,(x as *mut (u32,usize)).cast()),0);
    }
    assert_eq!(rustv_git_vector_verify_sorted(&v),-1);
    let mut at = 0;
    let key = rows.as_mut_ptr().cast();
    assert_eq!(rustv_git_vector_bsearch2(&mut at,&mut v,Some(compare_key),key),0);
    assert_eq!(compare_key(*v.slots.add(at),key),0);
    assert_eq!(rustv_git_vector_insert_sorted(&mut v,key,Some(reject)),-12);
    assert_eq!(v.size,301);
    rustv_git_vector_uniq(&mut v,None);
    assert_eq!(v.size,101);
    assert_eq!(rustv_git_vector_insert_null(&mut v,3,300),0);
    assert!((3..303).all(|i| (*v.slots.add(i)).is_null()));
    assert_eq!(rustv_git_vector_remove_range(&mut v,3,300),0);
    assert_eq!(rustv_git_vector_verify_sorted(&v),0);
    for i in 0..101 { assert_eq!((*(*v.slots.add(i)).cast::<(u32,usize)>()).0,i as u32); }
    rustv_git_vector_dispose(&mut v);
    assert!(v.slots.is_null());
}

unsafe fn check_queues() {
    for fixed in [false,true] {
        for ranked in [false,true] {
            let mut q: Queue = std::mem::zeroed();
            let cmp = if ranked { Some(compare_key as unsafe extern "C" fn(_,_) -> _) } else { None };
            assert_eq!(rustv_git_pqueue_init(&mut q, if fixed {4} else {0}, 13, cmp),0);
            let mut rows: Vec<_> = (0..521).map(|i: usize| (((i*59)%521) as u32,i)).collect();
            for x in &mut rows {
                assert_eq!(rustv_git_pqueue_insert(&mut q,(x as *mut (u32,usize)).cast()),0);
            }
            let want = if fixed {13} else {rows.len()};
            assert_eq!(q.size,want);
            for i in 0..want {
                let p = rustv_git_pqueue_pop(&mut q).cast::<(u32,usize)>();
                assert!(!p.is_null());
                if ranked {assert_eq!((*p).0 as usize,rows.len()-want+i);}
                else {assert_eq!((*p).1,want-1-i);}
            }
            assert!(rustv_git_pqueue_pop(&mut q).is_null());
            rustv_git_vector_dispose(&mut q);
        }
    }
}

unsafe extern "C" fn compare_key(a: *const c_void, b: *const c_void) -> c_int {
    let x = &*a.cast::<(u32,usize)>();
    let y = &*b.cast::<(u32,usize)>();
    if x.0 < y.0 { -7 } else if x.0 > y.0 { 19 } else { 0 }
}

unsafe fn check_sort() {
    rustv_git_tsort(null_mut(), 0, compare_key);
    for count in [1,2,15,16,17,31,32,33,63,64,65,1025,16385] {
        let mut rows: Vec<_> = (0..count).map(|i: usize| (((i*17) ^ (i/7)) as u32 % 13,i)).collect();
        let mut refs: Vec<_> = rows.iter_mut().map(|x| (x as *mut (u32,usize)).cast::<c_void>()).collect();
        rustv_git_tsort(refs.as_mut_ptr(), refs.len(), compare_key);
        let actual: Vec<_> = refs.iter().map(|p| *p.cast::<(u32,usize)>()).collect();
        rows.sort();
        assert_eq!(rows,actual);
    }
}

unsafe fn check_index_fields() {
    for value in [0, 127, 128, 4095, 16511, 16512, u64::MAX] {
        let width = rustv_git_encode_varint(null_mut(), 0, value);
        assert!((1..=10).contains(&width));
        let n = width as usize;
        let mut data = [0x55u8; 16];
        assert_eq!(rustv_git_encode_varint(data.as_mut_ptr(), n-1, value), -1);
        assert_eq!(data, [0x55; 16]);
        assert_eq!(rustv_git_encode_varint(data.as_mut_ptr(), n, value), width);
        assert_eq!(data[n], 0x55);
        data[n+1] = 0;
        let (mut used, mut tail) = (42,42);
        for size in 0..n+2 {
            assert_eq!(rustv_git_index_field(data.as_ptr(), size, &mut used, &mut tail), 0);
            assert_eq!((used,tail), (0,0));
        }
        assert_eq!(rustv_git_index_field(data.as_ptr(), data.len(), &mut used, &mut tail), value);
        assert_eq!((used,tail), (n,1));
    }
}

unsafe fn check_text() {
    for (buffer, scalar, width, chars, prefix) in [
        (b"".as_slice(), 0, -1, 0, 0),
        (b"\0abc", 0, 1, 4, 4),
        (b"\xf0\x9f\x8c\xb1!", 0x1f331, 4, 2, 5),
        (b"\xff\xc2\xa2", 0, -1, 2, 0),
        (b"\xc2\xa2\xe2\x82", 0xa2, 2, 3, 2),
        (b"\xef\xbf\xbe", 0, -1, 1, 3),
        (b"\xed\xa0\x80", 0, -1, 1, 3),
        (b"\xf4\x90\x80\x80", 0, -1, 1, 4),
    ] {
        let data = buffer.as_ptr().cast();
        let mut decoded = u32::MAX;
        assert_eq!(rustv_git_utf8_iterate(&mut decoded, data, buffer.len()), width);
        assert_eq!(decoded, scalar);
        assert_eq!(rustv_git_utf8_char_length(data, buffer.len()), chars);
        assert_eq!(rustv_git_utf8_valid_buf_length(data, buffer.len()), prefix);
    }
}

unsafe fn check_wildcards() {
    // The pathspec interface passes case folding only. Attributes also
    // request component-aware matching. Exercise all four combinations.
    let run = |mask: &[u8], name: &[u8], flags| {
        let p = CString::new(mask).unwrap();
        let n = CString::new(name).unwrap();
        rustv_git_wildmatch(p.as_ptr(), n.as_ptr(), flags)
    };
    for flags in 0..4 {
        let fold = flags & 1 != 0;
        let path = flags & 2 != 0;
        assert_eq!(run(b"src/*.rv", b"src/a/b.rv", flags), path as i32);
        assert_eq!(run(b"src/**/x", b"src/a/b/x", flags), 0);
        assert_eq!(run(b"src/**/x", b"src/x", flags), (!path) as i32);
        assert_eq!(run(b"**/SRC/[A-Z]\xff", b"dir/src/B\xff", flags), (!fold) as i32);
        assert_eq!(run(b"[![:digit:]]", b"/", flags), path as i32);
        assert_eq!(run(b"*.rv", b"note.rv.md", flags), 1);
        assert_eq!(run(b"[[:invalid:]]", b"a", flags), 1);
        assert_eq!(run(b"a\\*\\?", b"a*?", flags), 0);
        assert_eq!(run(b"", b"", flags), 0);
    }
    let mut mask = b"src/*.[ch]\0".as_ptr() as *mut c_char;
    let input = git_strarray { strings: &mut mask, count: 1 };
    let mut spec = null_mut();
    assert_eq!(git_pathspec_new(&mut spec, &input), 0);
    for (name, flags, hit) in [
        ("src/lib/name.c", 0, 1), ("SRC/Main.H", 1, 1),
        ("SRC/Main.H", 2, 0), ("src/readme.md", 0, 0),
    ] {
        let path = CString::new(name).unwrap();
        assert_eq!(git_pathspec_matches_path(spec, flags, path.as_ptr()), hit);
    }
    git_pathspec_free(spec);
}

// Invoke the actual libgit2 interface to check its return codes, ownership
// and output lengths. Exercise an invalid UTF-8 byte in both arguments.
unsafe fn check_patterns() {
    let mut pattern = null_mut();
    let text = b"abc\xff\n\0".as_ptr().cast();
    assert_eq!(git_regexp_compile(&mut pattern, b"^([A-Z]+)(z)?([\x80-\xff])$\0".as_ptr().cast(), 1), 0);
    assert_eq!(git_regexp_match(&pattern, text), 0);
    for n in 0..=5 {
        let mut out = [Span {start: 7, end: 8}; 6];
        assert_eq!(git_regexp_search(&pattern, text, n, out.as_mut_ptr()), 0);
        for (i, span) in out.iter().enumerate() {
            let expected = if i >= n { (7,8) } else {
                [(0,4),(0,3),(-1,-1),(3,4),(-1,-1)][i]
            };
            assert_eq!((span.start,span.end),expected);
        }
        assert_eq!(git_regexp_search(&pattern, b"abc\0".as_ptr().cast(), n, out.as_mut_ptr()),
                   GIT_ENOTFOUND as c_int);
    }
    git_regexp_dispose(&mut pattern);
    assert!(pattern.is_null());
    git_regexp_dispose(&mut pattern);
    let expr = b"(?<=:)(?=([A-Z]++))\\1-(?i:\\1)(?!\\w)\0";
    assert_eq!(git_regexp_compile(&mut pattern, expr.as_ptr().cast(), 0), 0);
    let mut out = [Span {start: 7, end: 8}; 3];
    let input = b":ABC-abc!\0".as_ptr().cast();
    assert_eq!(git_regexp_match(&pattern, input), 0);
    assert_eq!(git_regexp_search(&pattern, input, 3, out.as_mut_ptr()), 0);
    assert_eq!(out.map(|s| (s.start,s.end)), [(1,8),(1,4),(-1,-1)]);
    assert_eq!(git_regexp_match(&pattern, b":ABC-abc1\0".as_ptr().cast()), GIT_ENOTFOUND as c_int);
    git_regexp_dispose(&mut pattern);
    assert_eq!(git_regexp_compile(&mut pattern, b"([a-z]\0".as_ptr().cast(), 0), GIT_EINVALIDSPEC as c_int);
    assert!(pattern.is_null());
    assert!(!git_error_last().is_null());
    git_regexp_dispose(&mut pattern);
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).map(|s| CString::new(s).unwrap()).collect();
    let mut repo = null_mut();
    unsafe {
        assert!(git_libgit2_init() > 0);
        check_patterns();
        check_wildcards();
        check_text();
        check_index_fields();
        check_sort();
        check_queues();
        check_vectors();
        check_lines();
        check_objects();
        check_buffers();
        check_strings();
        check_trailers();
        check_dates();
        check_allocations();
        check_pools();
        check_signatures();
        check_config_parser();
        check_refspecs();
        check_zstream();
        check_delta();
        check_similarity(&args[1]);
        let code = git_clone(&mut repo, args[0].as_ptr(), args[1].as_ptr(), std::ptr::null());
        if code < 0 {
            let error = git_error_last();
            if !error.is_null() && !(*error).message.is_null() {
                eprintln!("{}", CStr::from_ptr((*error).message).to_string_lossy());
            }
            std::process::exit(1);
        }
        check_mailmap(repo,&args[1]);
        check_ident(repo);
        check_newlines(repo);
        git_repository_free(repo);
    }
}
"""


def exercise(folder):
    deps = BUILD / "stdlib-deps"
    exe = folder / "driver"
    subprocess.run(["rustc", "--edition=2021", "--extern", f"rustv_git={deps}/librustv_git.rlib",
                    "-L", deps, "-L", BUILD, "-", "-o", exe], input=CLONE.encode(), check=True)
    env = {k: v for k, v in os.environ.items() if not k.lower().endswith("_proxy") and not k.startswith("GIT_")}
    env.update(HOME=str(folder), XDG_CONFIG_HOME=str(folder), GIT_CONFIG_NOSYSTEM="1",
               GIT_CONFIG_GLOBAL=os.devnull, GIT_TERMINAL_PROMPT="0")
    repo = folder / "source"
    repo.mkdir()

    def git(*args, body=b""):
        return subprocess.check_output(["git", *args], input=body, cwd=repo, env=env, timeout=20)

    git("init", "-q", "-b", "main")
    payload = bytes(range(256)) * 543
    (repo / "payload").write_bytes(payload)
    (repo / ".mailmap").write_bytes(b"Blob <new> Old <old>\nBlob fallback <old>\n")
    git("add", "payload", ".mailmap")
    git("-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "-qm", "fixture")
    calls = []

    class Upload(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, *_):
            pass

        def reply(self, kind, data):
            calls.append((self.command, self.path))
            self.send_response(200)
            self.send_header("Content-Type", "application/x-git-upload-pack-" + kind)
            self.send_header("X-Empty", "")
            if mode == "chunks":
                self.send_header("Transfer-Encoding", "Chunked")
                self.end_headers()
                for offset in range(0, len(data), 37):
                    part = data[offset:offset + 37]
                    self.wfile.write(b'%x;extra="a;b"\r\n' % len(part) + part + b"\r\n")
                self.wfile.write(b"0\r\nTrace: complete\r\n\r\n")
            else:
                self.send_header("Content-Length", str(len(data)))
                if mode == "conflict":
                    self.send_header("Transfer-Encoding", "chunked")
                self.end_headers()
                self.wfile.write(data)

        def do_GET(self):
            refs = git("upload-pack", "--stateless-rpc", "--advertise-refs", ".")
            self.reply("advertisement", b"001e# service=git-upload-pack\n0000" + refs)

        def do_POST(self):
            raw = self.rfile.read(int(self.headers["Content-Length"]))
            self.reply("result", git("upload-pack", "--stateless-rpc", ".", body=raw))

    with ThreadingHTTPServer(("127.0.0.1", 0), Upload) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            address = f"http://127.0.0.1:{server.server_port}/example.git"
            discovery = ("GET", "/example.git/info/refs?service=git-upload-pack")
            for mode in ("fixed", "chunks", "conflict"):
                calls.clear()
                dest = folder / mode
                run = subprocess.run([exe, address, dest], env=env, capture_output=True, timeout=30)
                if mode == "conflict":
                    assert run.returncode == 1 and b"invalid Git HTTP response" in run.stderr, run
                    assert calls == [discovery], calls
                else:
                    assert run.returncode == 0, run.stderr
                    assert calls == [discovery, ("POST", "/example.git/git-upload-pack")], calls
                    assert (dest / "payload").read_bytes() == payload
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    if sys.platform == "win32":
        print("The Windows Git provider uses WinHTTP")
    else:
        with tempfile.TemporaryDirectory(dir=BUILD) as work:
            exercise(Path(work))
        print("Bundled Git allocators, pools, mailmaps, refspecs, configuration, signatures, dates, trailers, strings, path escapes, codecs, buffers, string lists, object names, newline and identity filters, lines, messages, vectors, similarity scores, pack deltas, compression windows, priority queues, stable sorting, index fields, path text, wildcards, pathspecs, regex captures, fixed and chunked clones, trailers and rejected framing passed")
