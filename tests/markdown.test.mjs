import test from 'node:test';
import assert from 'node:assert/strict';
import { parseMarkdown, tableText } from '../src/markdown.mjs';

function all(nodes) { return nodes.flatMap(node => [node, ...all(node.children)]); }

test('Markdown 支持标题、列表、引用、行内格式与代码块，复制代码保留缩进和换行', () => {
  const source = '# 标题\n\n> 引用 **加粗**\n\n1. 项目\n2. `行内`\n\n```ts\nconst x = "<div>";\n  x;\n```';
  const nodes = all(parseMarkdown(source));
  for (const tag of ['h1', 'blockquote', 'strong', 'ol', 'li', 'code']) assert.ok(nodes.some(n => n.tag === tag));
  const code = nodes.find(n => n.block === 'code');
  assert.equal(code.language, 'ts');
  assert.equal(code.text, 'const x = "<div>";\n  x;\n');
});

test('表格独立复制 TSV，保留中文、行列和行内文本，支持多个表格', () => {
  const nodes = parseMarkdown('| 名称 | 值 |\n| :--- | ---: |\n| **蓝鲸** | `a\tb` |\n\n段落\n\n| 第二张 | 数量 |\n| --- | --- |\n| 测试 | 2 |');
  const tables = nodes.filter(n => n.block === 'table');
  assert.equal(tables.length, 2);
  assert.equal(tableText(tables[0]), '名称\t值\n蓝鲸\ta b');
  assert.equal(tableText(tables[1]), '第二张\t数量\n测试\t2');
  assert.equal(all(tables[0].children).find(n => n.tag === 'th').attrs.style, 'text-align:left');
});

test('不执行 HTML，不加载远程图片，不允许脚本或本地链接', () => {
  const nodes = all(parseMarkdown('<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n![图片](https://example.com/tracker.png)\n\n[危险](javascript:alert(1)) [本地](file:///etc/passwd) [链接](https://example.com)'));
  assert.ok(!nodes.some(n => ['script', 'img', 'iframe'].includes(n.tag)));
  assert.ok(nodes.some(n => n.text?.includes('<script>')));
  const links = nodes.filter(n => n.attrs.href);
  assert.equal(links.length, 1);
  assert.equal(links[0].attrs.href, 'https://example.com');
  assert.equal(links[0].attrs.rel, 'noopener noreferrer');
});

test('不完整或空 Markdown 可正常解析，缩进代码和实体使用真实文本', () => {
  assert.deepEqual(parseMarkdown(''), []);
  const nodes = all(parseMarkdown('**未闭合\n\n    a < b\n\n&amp; &lt;'));
  assert.equal(nodes.find(n => n.block === 'code').text, 'a < b\n');
  assert.ok(nodes.some(n => n.text === '& <'));
});
