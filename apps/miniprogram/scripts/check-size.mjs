import { statSync, readdirSync } from 'node:fs'
const size = (path) =>
  statSync(path).isDirectory()
    ? readdirSync(path).reduce((n, f) => n + size(path + '/' + f), 0)
    : statSync(path).size
const bytes = size('miniprogram')
console.log(bytes, 'bytes / 1500000')
if (bytes >= 1500000) process.exitCode = 1
