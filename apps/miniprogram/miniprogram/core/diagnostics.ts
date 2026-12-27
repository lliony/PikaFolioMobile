// 仅输出白名单字段，禁止拼接运行时错误、地址或用户输入。
export function diagnostics(input: {
  count: number
  queue: number
  dark: boolean
  [key: string]: unknown
}) {
  return JSON.stringify(
    {
      version: '1.0.0',
      platform: '微信小程序',
      photos: Number.isSafeInteger(input.count) ? input.count : 0,
      queue: Number.isSafeInteger(input.queue) ? input.queue : 0,
      theme: input.dark ? 'dark' : 'light',
    },
    null,
    2,
  )
}
