// 公開の前の確認。プライバシーポリシーのないサイトを、うっかり公開しないようにする
import { existsSync } from 'node:fs'
import { PRIVACY_PATH } from '../build/documents'

if (!existsSync(PRIVACY_PATH)) {
  console.error('PRIVACY.md がないので、公開を止めました。PRIVACY.md が main に入ってから、もう一度実行してください')
  process.exit(1)
}
