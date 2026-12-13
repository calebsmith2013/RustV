// SPDX-License-Identifier: GPL-3.0-only
// Find direct melody calls without running a project. Edit only the
// selected literals, including shared top-level constants from Tune.
"use strict";
const melodySource = (() => {
    const scan = typeof module !== "undefined" ? require("./highlight.js").lanternSource : lanternSource;
    const constants = typeof module !== "undefined" ? require("./tune.js") : tuneSource;
    const voices = ["bell", "pluck", "sine", "triangle", "square", "saw"];
    const names = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    const fields = ["voice", "pattern", "bpm"];

    function read(source) {
        const {tokens, names, prefix} = scan(source);
        const project = {source, names, prefix, entries: []};
        if (!prefix) return project;
        const word = i => tokens[i]?.text;
        const bindings = new Map();
        for (const field of constants.read(source, {scoreText: true})) {
            if (field.type === "text" || field.type === "int") bindings.set(field.name, {...field, original: field.value});
        }
        // If a local can also supply this name, leave the call to the author.
        for (let i = 0; i < tokens.length; i++) {
            if (["let", "mut", "for", "text", "int"].includes(word(i - 1))) bindings.delete(word(i));
        }
        function literal(i, type) {
            const field = bindings.get(word(i));
            if (field?.type === type) return field;
            const token = tokens[i];
            const raw = token.text;
            if (type === "text" ? !/^"(?:\\["\\nt]|[^"\\\x00-\x1f])*"$/.test(raw) : !/^\d(?:_?\d)*$/.test(raw)) return;
            const value = type === "text" ? JSON.parse(raw) : raw.replaceAll("_", "");
            return {start: token.at, end: token.at + raw.length, value, original: value, type};
        }
        for (let i = 0; i < tokens.length; i++) {
            if (word(i) !== prefix || word(i + 1) !== "." || word(i + 2) !== "melody" ||
                word(i + 3) !== "(" || word(i + 5) !== "," || word(i + 7) !== ",") continue;
            const end = i + (word(i + 9) === "," ? 10 : 9);
            if (word(end) !== ")") continue;
            const voice = literal(i + 4, "text"), pattern = literal(i + 6, "text"), bpm = literal(i + 8, "int");
            if (!voice || !pattern || !bpm || voice === pattern || !voices.includes(voice.value)) continue;
            const label = pattern.name || (word(i - 1) === "=" && word(i - 2)) || voice.value;
            project.entries.push({voice, pattern, bpm, label, start: tokens[i].at, end: tokens[end].at + 1,
                line: tokens[i].line});
        }
        return project;
    }

    function create(project) {
        let label = "theme";
        for (let n = 2; project.names.has(label); n++) label = "theme_" + n;
        project.names.add(label);
        const entry = {label, added: true, voice: {value: "bell"}, bpm: {value: "240"},
            pattern: {value: "C4 E4 G4 C5 | B4 ~ G4 ."}};
        project.entries.push(entry);
        return entry;
    }

    function key(note) {
        const match = /^([A-Ga-g])([#b]?)([0-8])$/.exec(note);
        if (!match) return;
        return (Number(match[3]) + 1) * 12 + names.indexOf(match[1].toUpperCase()) +
            (match[2] === "#" ? 1 : match[2] === "b" ? -1 : 0);
    }

    function name(n) {
        if (n === 11) return "Cb0";
        if (n === 120) return "B#8";
        if (n >= 12 && n <= 119) return names[n % 12] + (Math.floor(n / 12) - 1);
    }

    function parse(pattern) {
        if (new TextEncoder().encode(pattern).length > 8192) throw Error("Use up to 8192 bytes for a score.");
        const words = pattern.match(/[^\p{White_Space}]+/gu) || [], beats = [];
        for (const [index, word] of words.entries()) {
            if (word === "|") continue;
            if (word === "~" && !beats.length) throw Error("Start with a note, chord or rest.");
            const notes = word === "~" ? beats.at(-1).notes : word === "." ? [] : word.split("+");
            if (notes.length > 6) throw Error("Beat " + (beats.length + 1) + " can have up to six notes.");
            const keys = notes.map(key);
            if (keys.includes(undefined)) throw Error("Check beat " + (beats.length + 1) + ". Try C4, F#4, Bb3 or a dot for a rest.");
            beats.push({index, word, notes, keys, bar: words[index - 1] === "|"});
        }
        if (!beats.length) throw Error("Enter a note like C4, a chord like C4+E4 or a dot for a rest.");
        return {words, beats};
    }

    function tempo(bpm) {
        return /^\d+$/.test(bpm) && Number(bpm) >= 30 && Number(bpm) <= 480;
    }

    function validate(entry, score = parse(entry.pattern.value)) {
        const bpm = entry.bpm.value;
        if (!voices.includes(entry.voice.value)) throw Error("Choose a Lantern instrument.");
        if (!tempo(bpm)) throw Error("Use a tempo from 30 to 480 BPM.");
        if (score.beats.length * 60 > 32 * bpm) throw Error("A melody can last 32 seconds. Shorten it or raise the tempo.");
        return score;
    }

    function change(score, index, action) {
        const {beats} = score, words = score.words.slice();
        if (action === "add") words.push(".");
        else if (action === "remove") {
            if (beats.length <= 1) throw Error("Keep at least one beat.");
            words.splice(beats.at(-1).index);
            while (words.at(-1) === "|") words.pop();
        } else if (action === "higher" || action === "lower") {
            const delta = action === "higher" ? 1 : -1;
            for (const beat of beats) {
                if (beat.word === "~" || !beat.keys.length) continue;
                const labels = beat.keys.map(n => name(n + delta));
                if (labels.includes(undefined)) throw Error("That would move a note outside octaves 0 through 8.");
                words[beat.index] = labels.join("+");
            }
        } else {
            const beat = beats[index];
            if (action === "." || action === "~") {
                if (action === "~" && !index) throw Error("Only a later beat can hold the previous one.");
                words[beat.index] = action;
            } else {
                const notes = beat.word === "~" ? [] : beat.notes.slice();
                const match = notes.findIndex(note => key(note) === action);
                if (match >= 0) notes.splice(match, 1);
                else if (notes.length < 6) notes.push(name(action));
                else throw Error("Remove a note before adding a seventh.");
                words[beat.index] = notes.join("+") || ".";
            }
        }
        return words.join(" ");
    }

    function write(project) {
        const edits = new Set();
        let output = project.source, extra = "";
        for (const entry of project.entries) {
            if (!entry.added && fields.every(key => entry[key].value === entry[key].original)) continue;
            validate(entry);
            if (entry.added) {
                const {prefix} = project;
                extra += "\nfn " + entry.label + "() -> result<" + prefix + ".Sound> {\n    " +
                    prefix + ".melody(" + JSON.stringify(entry.voice.value) + ", " + JSON.stringify(entry.pattern.value) +
                    ", " + entry.bpm.value + ")\n}\n";
            } else {
                for (const key of fields) if (entry[key].value !== entry[key].original) edits.add(entry[key]);
            }
        }
        for (const field of Array.from(edits).sort((a, b) => b.start - a.start)) {
            const raw = field.type === "text" ? JSON.stringify(field.value) : field.value;
            output = output.slice(0, field.start) + raw + output.slice(field.end);
        }
        const text = output + (extra && !output.endsWith("\n") ? "\n" : "") + extra;
        if (new TextEncoder().encode(text).length > 32768) throw Error("Keep the program under 32 KiB.");
        return text;
    }

    return {read, create, key, name, parse, tempo, validate, change, write, voices, fields};
})();
if (typeof module !== "undefined") module.exports = melodySource;
