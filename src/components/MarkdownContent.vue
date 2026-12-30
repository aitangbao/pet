<script lang="ts">
import { computed, defineComponent, h, type VNodeChild } from 'vue';
import { parseMarkdown, tableText, type MarkdownNode } from '../markdown.mjs';
import CopyButton from './CopyButton.vue';

/** 通过 Vue 文本节点展示回答，代码与表格的按钮只复制对应块的内容。 */
export default defineComponent({
  props: { content: { type: String, required: true } },
  setup(props) {
    const tree = computed(() => parseMarkdown(props.content));
    function render(node: MarkdownNode, index: number): VNodeChild {
      if (node.tag === '#text') return node.text ?? '';
      if (node.block === 'code') {
        return h('section', { class: 'markdown-block', key: index }, [
          h('div', { class: 'markdown-toolbar' }, [
            h('span', node.language || '代码'),
            h(CopyButton, { text: node.text ?? '', label: '复制代码' }),
          ]),
          h('pre', [h('code', node.text ?? '')]),
        ]);
      }
      const element = h(node.tag, { ...node.attrs, key: index }, node.children.map(render));
      if (node.block === 'table') {
        return h('section', { class: 'markdown-block', key: index }, [
          h('div', { class: 'markdown-toolbar' }, [
            h('span', '表格'),
            h(CopyButton, { text: tableText(node), label: '复制表格' }),
          ]),
          h('div', { class: 'markdown-table-scroll', tabindex: 0, 'aria-label': '可横向滚动的表格' }, [element]),
        ]);
      }
      return element;
    }
    return () => h('div', { class: 'markdown-content' }, tree.value.map(render));
  },
});
</script>

<style scoped>
.markdown-content { min-width: 0; overflow-wrap: anywhere; line-height: 1.7; }
.markdown-content :deep(p) { margin: 0 0 10px; }
.markdown-content :deep(> :last-child) { margin-bottom: 0; }
.markdown-content :deep(h1), .markdown-content :deep(h2), .markdown-content :deep(h3),
.markdown-content :deep(h4), .markdown-content :deep(h5), .markdown-content :deep(h6) {
  margin: 16px 0 8px; color: var(--text-strong); font-weight: 650; line-height: 1.4;
}
.markdown-content :deep(> :first-child) { margin-top: 0; }
.markdown-content :deep(h1) { font-size: 1.45em; }
.markdown-content :deep(h2) { font-size: 1.28em; }
.markdown-content :deep(h3) { font-size: 1.13em; }
.markdown-content :deep(h4), .markdown-content :deep(h5), .markdown-content :deep(h6) { font-size: 1em; }
.markdown-content :deep(ul), .markdown-content :deep(ol) { margin: 8px 0; padding-left: 22px; }
.markdown-content :deep(li > p) { margin: 0; }
.markdown-content :deep(blockquote) {
  margin: 10px 0; padding: 3px 12px; border-left: 3px solid var(--brand-border); color: var(--text-muted);
}
.markdown-content :deep(a) { color: var(--brand-strong); text-decoration: underline; }
.markdown-content :deep(hr) { margin: 14px 0; border: 0; border-top: 1px solid var(--border); }
.markdown-content :deep(code) {
  padding: 2px 4px; border-radius: 4px; background: var(--surface-muted);
  font-family: var(--font-mono); font-size: .9em;
}
.markdown-content :deep(.markdown-block) {
  max-width: 100%; margin: 10px 0; overflow: hidden;
  border: 1px solid var(--border); border-radius: 8px; background: var(--surface-muted);
}
.markdown-content :deep(.markdown-toolbar) {
  display: flex; align-items: center; justify-content: space-between; gap: 8px;
  padding: 3px 8px; border-bottom: 1px solid var(--border); color: var(--text-muted); font-size: 11px;
}
.markdown-content :deep(pre) { max-width: 100%; margin: 0; padding: 10px; overflow-x: auto; line-height: 1.6; }
.markdown-content :deep(pre code) { padding: 0; background: transparent; white-space: pre; overflow-wrap: normal; }
.markdown-content :deep(.markdown-table-scroll) { max-width: 100%; overflow-x: auto; }
.markdown-content :deep(table) { width: 100%; border-collapse: collapse; font-size: .95em; }
.markdown-content :deep(th), .markdown-content :deep(td) {
  min-width: 65px; padding: 7px 10px; border: 1px solid var(--border); text-align: left;
}
.markdown-content :deep(th) { background: var(--brand-soft); color: var(--text-strong); font-weight: 600; }
.markdown-content :deep(tbody tr:nth-child(even)) { background: var(--surface); }
</style>
