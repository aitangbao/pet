/** 发布前检查版本标签和所有应用版本一致，避免安装包与标签内容不匹配。 */
import { readFileSync, appendFileSync } from 'node:fs';

const packageVersion = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8')).version;
const tauriVersion = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8')).version;
const cargo = readFileSync(new URL('../src-tauri/Cargo.toml', import.meta.url), 'utf8');
const cargoVersion = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
const tag = process.env.RELEASE_TAG;
if (!/^v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(tag ?? '') || tag !== `v${packageVersion}` || packageVersion !== tauriVersion || packageVersion !== cargoVersion) {
  throw new Error('发布标签与 package.json、Cargo.toml 或 tauri.conf.json 版本不一致。');
}
if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `tag=${tag}\n`);
console.log(`版本校验通过：${tag}`);
