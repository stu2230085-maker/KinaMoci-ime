import { Marked, type Token, type Tokens } from 'marked'

export interface MarkdownOptions {
  /** 見出しを何段下げるか(ページの中の見出しの順番に合わせる) */
  headingShift: number
  /** GitHub のリリースと同じに、改行をそのまま改行にする */
  breaks?: boolean
  /** @名前 を GitHub のページへのリンクにする */
  mentions?: boolean
  /** 相対リンクの直し方 */
  resolveLink?: (href: string) => string
  /** 見出しに付ける id。省くと付けない */
  headingId?: (text: string) => string
}

export function escapeHtml(text: string): string {
  return text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
}

/** 装飾を外した文字だけを取り出す */
export function plainText(tokens: readonly Token[]): string {
  return tokens
    .map((token) => {
      if (token.type === 'br') return ' '
      if (token.type === 'html') return ''
      if ('tokens' in token && token.tokens) return plainText(token.tokens)
      return 'text' in token ? String(token.text) : ''
    })
    .join('')
}

function safeHref(href: string): string | null {
  return /^(https?:\/\/|\/|#)/i.test(href) ? href : null
}

/**
 * Markdown を HTML にする。元の文の中の HTML は、動かさずに文字として出す(コメントは捨てる)。
 * 画像は、見た人の通信が外に出ないように、リンクにする。
 */
export function createMarkdown(options: MarkdownOptions): Marked {
  const resolve = (href: string) => safeHref(options.resolveLink?.(href) ?? href)
  const link = (href: string, inner: string) => {
    const url = resolve(href)
    return url === null ? inner : `<a href="${escapeHtml(url)}">${inner}</a>`
  }

  const marked = new Marked({
    gfm: true,
    breaks: options.breaks ?? false,
    renderer: {
      html({ text }: Tokens.HTML | Tokens.Tag) {
        return escapeHtml(text.replace(/<!--[\s\S]*?-->/g, ''))
      },
      heading({ tokens, depth }: Tokens.Heading) {
        const level = Math.min(6, depth + options.headingShift)
        const id = options.headingId?.(plainText(tokens))
        const attribute = id ? ` id="${escapeHtml(id)}"` : ''
        return `<h${level}${attribute}>${this.parser.parseInline(tokens)}</h${level}>\n`
      },
      link({ href, tokens }: Tokens.Link) {
        return link(href, this.parser.parseInline(tokens))
      },
      image({ href, text }: Tokens.Image) {
        return link(href, escapeHtml(text || href))
      },
      // 幅の広い表だけを横に動かせるように、枠で包む
      table(token: Tokens.Table) {
        const row = (cells: Tokens.TableCell[], tag: 'th' | 'td') =>
          `<tr>${cells.map((cell) => `<${tag}>${this.parser.parseInline(cell.tokens)}</${tag}>`).join('')}</tr>`
        const body = token.rows.map((cells) => row(cells, 'td')).join('')
        return `<div class="table" tabindex="0"><table><thead>${row(token.header, 'th')}</thead><tbody>${body}</tbody></table></div>\n`
      },
    },
  })

  if (options.mentions) {
    marked.use({
      extensions: [
        {
          name: 'mention',
          level: 'inline',
          start: (src: string) => src.match(/(?<![\w@/])@[a-z\d]/i)?.index,
          tokenizer(src: string) {
            const match = /^@([a-z\d](?:[a-z\d-]{0,38}))(?![\w@/])/i.exec(src)
            return match ? { type: 'mention', raw: match[0], text: match[0], login: match[1] } : undefined
          },
          renderer: (token) => `<a href="https://github.com/${token['login']}">${token['text']}</a>`,
        },
      ],
    })
  }
  return marked
}
