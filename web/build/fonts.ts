import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import type { HtmlTagDescriptor, Plugin } from 'vite'
import { documentCharacters } from './documents.ts'
import { subset } from './subset.ts'

const WEB = resolve(import.meta.dirname, '..')
/** 絞ったフォントと CSS の置き場所(ビルドのたびに作る) */
const OUTPUT = resolve(WEB, '.fonts')
const FAMILY = 'KinaMoci Text'
const WEIGHTS = [400, 500, 700, 900]

/** 最初に見えるところで使うもの。<head> で先に読み込ませる */
const PRELOAD_WEIGHTS = [400, 700, 900]
const LOGO_FONT = 'node_modules/@fontsource/rethink-sans/files/rethink-sans-latin-800-normal.woff2'
/** 文書のページ。文書だけで使う字も、先に読み込ませる */
const DOCUMENT_PAGES = ['guide.html', 'privacy.html']

function readSources(directory: string): string[] {
  return readdirSync(directory, { recursive: true, encoding: 'utf8' })
    .filter((path) => /\.tsx?$/.test(path))
    .map((path) => readFileSync(resolve(directory, path), 'utf8'))
}

/** コメントの中にしかない字は入れない */
const withoutComments = (code: string) => code.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|\s)\/\/.*$/gm, '')

/** 画面に出る字。control は制御文字(改行など) */
function charactersIn(text: string): Set<string> {
  return new Set([...text].filter((character) => /[^\p{C}\p{Z}]/u.test(character)))
}

/** どのページにも要る字: 画面のコードに書いてある文(急ぎ打ちのお手本も)と、英数字、日付や数 */
function commonCharacters(): Set<string> {
  const ascii = Array.from({ length: 0x7f - 0x20 }, (_, i) => String.fromCharCode(0x20 + i))
  const sources = ['src', 'shared'].flatMap((directory) => readSources(resolve(WEB, directory)))
  return new Set([...ascii, '\u3000', ...charactersIn(sources.map(withoutComments).join(''))])
}

/** 字の一覧を、CSS の unicode-range にする */
function unicodeRange(characters: ReadonlySet<string>): string {
  const points = [...characters].map((character) => character.codePointAt(0)!).sort((a, b) => a - b)
  const ranges: [number, number][] = []
  for (const point of points) {
    const last = ranges.at(-1)
    if (last && point === last[1] + 1) last[1] = point
    else ranges.push([point, point])
  }
  const hex = (point: number) => point.toString(16).toUpperCase()
  return ranges.map(([from, to]) => `U+${hex(from)}${from === to ? '' : `-${hex(to)}`}`).join(', ')
}

async function generate(): Promise<void> {
  const common = commonCharacters()
  const documents = new Set([...charactersIn(documentCharacters())].filter((character) => !common.has(character)))
  mkdirSync(OUTPUT, { recursive: true })

  const faces: string[] = []
  for (const [name, characters] of Object.entries({ common, documents })) {
    for (const weight of WEIGHTS) {
      const source = resolve(
        WEB,
        `node_modules/@fontsource/zen-kaku-gothic-new/files/zen-kaku-gothic-new-japanese-${weight}-normal.woff2`,
      )
      writeFileSync(resolve(OUTPUT, `${name}-${weight}.woff2`), await subset(readFileSync(source), characters))
      faces.push(`@font-face {
  font-family: '${FAMILY}';
  font-weight: ${weight};
  font-display: block;
  src: url('./${name}-${weight}.woff2') format('woff2');
  unicode-range: ${unicodeRange(characters)};
}`)
    }
  }
  writeFileSync(resolve(OUTPUT, 'fonts.css'), `${faces.join('\n')}\n`)
}

/**
 * 日本語のフォントを、サイトで使う字だけに絞る。大きいままだと、あとから届いて文字の形が変わって見えるため。
 * ここにない字(あとから出たリリースの説明など)は、src/styles/japanese-font.ts の分割したフォントで補う
 */
export function fonts(): Plugin {
  return {
    name: 'kinamoci:fonts',
    config: generate,
    transformIndexHtml: {
      order: 'pre',
      handler(_html, { filename }) {
        const isDocument = DOCUMENT_PAGES.some((page) => filename.endsWith(page))
        const files = [
          LOGO_FONT,
          ...PRELOAD_WEIGHTS.map((weight) => `.fonts/common-${weight}.woff2`),
          ...(isDocument ? PRELOAD_WEIGHTS.map((weight) => `.fonts/documents-${weight}.woff2`) : []),
        ]
        // typing/result.html は 1 つ下にある
        const root = filename.replaceAll('\\', '/').endsWith('/typing/result.html') ? '../' : './'
        return files.map(
          (file): HtmlTagDescriptor => ({
            tag: 'link',
            attrs: { rel: 'preload', href: root + file, as: 'font', type: 'font/woff2', crossorigin: '' },
            injectTo: 'head',
          }),
        )
      },
    },
  }
}
