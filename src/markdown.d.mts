/** 安全 Markdown 语法树；属性由解析模块白名单生成。 */
export interface MarkdownNode {
  tag: string;
  text?: string;
  attrs: Record<string, string>;
  children: MarkdownNode[];
  block?: 'code' | 'table';
  language?: string;
}
export function parseMarkdown(source: string): MarkdownNode[];
export function tableText(table: MarkdownNode): string;
