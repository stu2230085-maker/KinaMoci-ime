import { bindings, defineConfig, triggers } from 'cf/config'
import * as entrypoint from './worker/index.ts' with { type: 'cf-worker' }

export default defineConfig({
  worker: {
    name: 'kinamoci-web',
    compatibilityDate: '2026-12-01',
    entrypoint,
    domains: ['kinamoci.skyia.jp'],
    workersDev: false,
    previewUrls: false,
    assets: {
      // トップ(リリースの情報を HTML に入れる)と、ダウンロードの短い URL だけ Worker を通す。ほかは静的なファイルのまま配る
      runWorkerFirst: ['/', '/download/*'],
      htmlHandling: 'auto-trailing-slash',
      notFoundHandling: '404-page',
    },
    // 1 時間ごとに GitHub のリリースを読む
    triggers: [triggers.scheduled({ schedule: '17 * * * *' })],
    // 見た人の記録を残さない(プライバシーポリシーの「公式サイト」)
    observability: { enabled: false, logs: { enabled: false }, traces: { enabled: false } },
    logpush: false,
    env: {
      ASSETS: bindings.assets(),
      // リリースの情報とダウンロード数の置き場所。id を書かないと、最初の公開のときに作られる
      SITE_DATA: bindings.kv(),
    },
  },
})
