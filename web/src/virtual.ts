/** build/documents.ts が、リポジトリの Markdown から作るもの */
export interface GuideContent {
  version: string
  documents: {
    id: string
    title: string
    sections: { id: string; title: string }[]
    html: string
  }[]
}

export interface PrivacyContent {
  /** 版と制定日 */
  lead: string
  sections: { summary: boolean; html: string }[]
}
