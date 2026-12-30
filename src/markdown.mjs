import MarkdownIt from 'markdown-it';

// 仅使用解析后的语法节点；禁用原始 HTML，不生成或执行模型提供的 HTML。
const parser = new MarkdownIt({ html: false, breaks: true, linkify: true });
const tags = new Set(['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'blockquote',
  'ul', 'ol', 'li', 'strong', 'em', 's', 'a', 'table', 'thead', 'tbody', 'tr', 'th', 'td']);

/** 只保留可展示属性，禁止模型内容控制事件、样式或导航至本地及脚本协议。 */
function attributes(token) {
  const attrs = {};
  if (token.tag === 'a') {
    const href = token.attrGet('href') ?? '';
    if (/^(https?:\/\/|mailto:)/i.test(href)) {
      attrs.href = href;
      attrs.target = '_blank';
      attrs.rel = 'noopener noreferrer';
    }
  }
  if (token.tag === 'ol' && /^\d+$/.test(token.attrGet('start') ?? '')) {
    attrs.start = token.attrGet('start');
  }
  if (token.tag === 'th' || token.tag === 'td') {
    const align = token.attrGet('style')?.match(/^text-align:(left|center|right)$/)?.[1];
    if (align) attrs.style = `text-align:${align}`;
  }
  return attrs;
}

function text(value) { return { tag: '#text', text: value, attrs: {}, children: [] }; }

/** 将 Markdown token 转为受限语法树；图片只显示替代文字，不自动请求外部图片。 */
function nodes(tokens) {
  const root = [];
  const stack = [root];
  for (const token of tokens) {
    const current = stack.at(-1);
    if (token.nesting === -1) {
      if (stack.length > 1) stack.pop();
    } else if (token.nesting === 1) {
      const tag = tags.has(token.tag) ? token.tag : 'span';
      const node = { tag, attrs: attributes(token), children: [] };
      if (tag === 'table') node.block = 'table';
      current.push(node);
      stack.push(node.children);
    } else if (token.type === 'inline') {
      current.push(...nodes(token.children ?? []));
    } else if (token.type === 'fence' || token.type === 'code_block') {
      current.push({ tag: 'pre', block: 'code', text: token.content,
        language: token.info.trim().split(/\s+/)[0].slice(0, 40), attrs: {}, children: [] });
    } else if (token.type === 'code_inline') {
      current.push({ tag: 'code', attrs: {}, children: [text(token.content)] });
    } else if (token.type === 'softbreak' || token.type === 'hardbreak') {
      current.push({ tag: 'br', attrs: {}, children: [] });
    } else if (token.type === 'hr') {
      current.push({ tag: 'hr', attrs: {}, children: [] });
    } else if (token.content) {
      current.push(text(token.content));
    }
  }
  return root;
}

export function parseMarkdown(source) { return nodes(parser.parse(source, {})); }

function plainText(node) {
  if (node.tag === 'br') return ' ';
  return node.text ?? node.children.map(plainText).join('');
}

/** 表格复制为 TSV；单元格中的换行和制表符压成空格，保持粘贴后的行列对应。 */
export function tableText(table) {
  const rows = [];
  function visit(node) {
    if (node.tag === 'tr') {
      rows.push(node.children.map(cell => plainText(cell).replace(/[\t\r\n]+/g, ' ')).join('\t'));
    } else node.children.forEach(visit);
  }
  visit(table);
  return rows.join('\n');
}
