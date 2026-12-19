import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { compress, decompress } from 'woff2-encoder'

/** 使う HarfBuzz の関数だけ(C の API。ポインターは数) */
interface HarfBuzz {
  memory: { buffer: ArrayBuffer }
  _initialize(): void
  malloc(size: number): number
  free(pointer: number): void
  hb_blob_create(data: number, length: number, mode: number, userData: number, destroy: number): number
  hb_blob_destroy(blob: number): void
  hb_blob_get_data(blob: number, length: number): number
  hb_blob_get_length(blob: number): number
  hb_face_create(blob: number, index: number): number
  hb_face_destroy(face: number): void
  hb_face_reference_blob(face: number): number
  hb_set_add(set: number, value: number): void
  hb_subset_input_create_or_fail(): number
  hb_subset_input_destroy(input: number): void
  hb_subset_input_unicode_set(input: number): number
  hb_subset_or_fail(face: number, input: number): number
}

const HB_MEMORY_MODE_READONLY = 1

async function load(): Promise<HarfBuzz> {
  const wasm = readFileSync(fileURLToPath(import.meta.resolve('harfbuzzjs/dist/harfbuzz-subset.wasm')))
  const { instance } = await WebAssembly.instantiate(wasm)
  const harfbuzz = instance.exports as unknown as HarfBuzz
  harfbuzz._initialize()
  return harfbuzz
}

/** woff2 のフォントから、characters の字だけを抜き出した woff2 を作る */
export async function subset(font: Uint8Array, characters: ReadonlySet<string>): Promise<Uint8Array> {
  const source = await decompress(font)
  const hb = await load()

  const data = hb.malloc(source.length)
  new Uint8Array(hb.memory.buffer).set(source, data)
  const blob = hb.hb_blob_create(data, source.length, HB_MEMORY_MODE_READONLY, 0, 0)
  const face = hb.hb_face_create(blob, 0)
  const input = hb.hb_subset_input_create_or_fail()
  const unicodes = hb.hb_subset_input_unicode_set(input)
  for (const character of characters) hb.hb_set_add(unicodes, character.codePointAt(0)!)

  const subsetFace = hb.hb_subset_or_fail(face, input)
  if (subsetFace === 0) throw new Error('フォントを絞れませんでした')
  const result = hb.hb_face_reference_blob(subsetFace)
  // メモリは途中で広がることがあるので、読む直前に見る
  const start = hb.hb_blob_get_data(result, 0)
  const bytes = new Uint8Array(hb.memory.buffer).slice(start, start + hb.hb_blob_get_length(result))
  // harfbuzz は 1 回ごとに読み込み直して捨てるので、片付けはいらない
  return compress(bytes)
}
