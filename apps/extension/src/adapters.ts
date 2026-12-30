// Capabilities are deliberately per action. Manual text input has no website API.
export type Adapter = {
  label: string
  capture: 'pasted-text'
  continuation: 'manual-paste'
  detectsAccount: false
  detectsProject: false
  readsPages: false
  readsFiles: false
}

const manualText = {
  capture: 'pasted-text',
  continuation: 'manual-paste',
  detectsAccount: false,
  detectsProject: false,
  readsPages: false,
  readsFiles: false
} as const

export const adapters = {
  chatgpt: { ...manualText, label: 'ChatGPT' },
  other: { ...manualText, label: 'Other' }
} satisfies Record<string, Adapter>
export type Source = keyof typeof adapters
