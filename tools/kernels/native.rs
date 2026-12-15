// SPDX-License-Identifier: GPL-3.0-only
// Use 64-bit unsigned values and the same masked state as RustV.
fn advance(state: u64) -> u64 {
    let a = state ^ ((state << 13) & 4_294_967_295);
    let b = a ^ (a >> 17);
    b ^ ((b << 5) & 4_294_967_295)
}

fn arithmetic(count: u64, mut state: u64) -> u64 {
    for _ in 0..count {
        let a = state ^ ((state << 13) & 4_294_967_295);
        let b = a ^ (a >> 17);
        state = b ^ ((b << 5) & 4_294_967_295);
    }
    state
}

fn calls(count: u64, mut state: u64) -> u64 {
    for _ in 0..count {
        state = advance(state);
    }
    state
}

fn indexed(count: u64, mut state: u64) -> u64 {
    let mut table = Vec::new();
    for _ in 0..131072 {
        state = advance(state);
        table.push(state);
    }
    let mut answer = 0;
    for _ in 0..count {
        state = advance(state);
        answer += table[(state & 131071) as usize];
    }
    answer
}

struct Entry {
    name: String,
    code: u64,
}

fn records(count: u64, mut state: u64) -> u64 {
    let mut entries = Vec::new();
    for _ in 0..4096 {
        state = advance(state);
        entries.push(Entry {
            name: state.to_string(),
            code: state,
        });
    }
    let mut answer = 0;
    for _ in 0..count {
        state = advance(state);
        let item = &entries[(state & 4095) as usize];
        answer += item.code + item.name.len() as u64;
    }
    answer
}

fn fields(count: u64, mut state: u64) -> u64 {
    let mut entries = Vec::new();
    for _ in 0..4096 {
        state = advance(state);
        entries.push(Entry {
            name: state.to_string(),
            code: state,
        });
    }
    let mut answer = 0;
    for _ in 0..count {
        state = advance(state);
        let slot = (state & 4095) as usize;
        answer += entries[slot].code;
        if entries[slot].name.starts_with("1") {
            answer += 1;
        }
    }
    answer
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let name = arguments.next().unwrap();
    let count = arguments.next().unwrap().parse().unwrap();
    let seed = arguments.next().unwrap().parse().unwrap();
    let answer = match name.as_str() {
        "arithmetic" => arithmetic(count, seed),
        "calls" => calls(count, seed),
        "indexed" => indexed(count, seed),
        "records" => records(count, seed),
        "fields" => fields(count, seed),
        _ => panic!("unknown kernel"),
    };
    println!("{answer}");
}
