declare module 'virtual:guide' {
  const content: import('./virtual').GuideContent
  export default content
}

declare module 'virtual:privacy' {
  /** PRIVACY.md がまだないときは null */
  const content: import('./virtual').PrivacyContent | null
  export default content
}
