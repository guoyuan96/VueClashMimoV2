
import test from 'node:test'; import assert from 'node:assert'; import fs from 'node:fs';
const read=p=>fs.readFileSync(new URL(p,import.meta.url),'utf8');
test('version consistent package/tauri/cargo',()=>{const v=JSON.parse(read('../package.json')).version;assert.equal(JSON.parse(read('../src-tauri/tauri.conf.json')).version,v);assert.match(read('../src-tauri/Cargo.toml'),new RegExp('^version = "'+v.replace(/\./g,'\\.')+'"','m'))});
test('ports separated from V1',()=>{const rs=read('../src-tauri/src/app.rs');assert.match(rs,/45617/);assert.match(rs,/19091/);assert.match(rs,/46619/)});
test('brand ClashMimoV2 no red err box',()=>{const vue=read('../src/App.vue');assert.match(vue,/ClashMimoV2/);assert.doesNotMatch(vue,/class="err"/)});
