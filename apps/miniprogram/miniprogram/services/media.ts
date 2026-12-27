import { writeExif } from '../core/exifWriter'
import { Meta } from '../core/types'
import { exif } from '../core/exif'
import { db, basePhoto, toast } from './store'
import { hash } from './canvas'
import { HttpAdapter } from '../core/quickTransfer'
export const fs = wx.getFileSystemManager()
export const local = (name: string) => wx.env.USER_DATA_PATH + '/' + name
export function choose(count: number) {
  return new Promise<string[]>((resolve, reject) =>
    wx.chooseMedia({
      count,
      mediaType: ['image'],
      sourceType: ['album'],
      sizeType: ['original'],
      success: (r) => resolve(r.tempFiles.map((f) => f.tempFilePath)),
      fail: (e) => (e.errMsg.includes('cancel') ? resolve([]) : reject(e)),
    }),
  )
}
export function read(path: string) {
  return fs.readFileSync(path) as ArrayBuffer
}
export async function importPhoto(source: string | ArrayBuffer, name?: string) {
  const p = basePhoto(),
    bytes = typeof source === 'string' ? read(source) : source
  const a = new Uint8Array(bytes)
  const ext =
    a[0] === 255 && a[1] === 216
      ? 'jpg'
      : a[0] === 137 && a[1] === 80
        ? 'png'
        : a[0] === 82 && a[8] === 87
          ? 'webp'
          : ''
  if (!ext) throw Error('仅支持 JPG、PNG、WebP')
  p.path = local('photo-' + p.id + '.' + ext)
  const original = typeof source === 'string' ? source.split('/').pop() : ''
  p.name =
    name ||
    (original && /\.(jpe?g|png|webp)$/i.test(original)
      ? original
      : 'IMG_' + p.id.slice(6, 13) + '.' + ext)
  try {
    fs.writeFileSync(p.path, bytes)
    const r = await wx.getImageInfo({ src: p.path })
    if (!r.width || !r.height || r.width * r.height > 50000000) throw Error('图片尺寸超限')
    p.width = r.width
    p.height = r.height
    p.meta = exif(bytes)
    const date = p.meta.date?.replace(/^(\d+):(\d+):(\d+) /, '$1/$2/$3 ')
    if (date && Number.isFinite(Date.parse(date))) p.time = Date.parse(date)
    p.hash = await hash(p.path).catch(() => undefined)
    db.state.photos.unshift(p)
    if (!db.save()) {
      db.state.photos.shift()
      throw Error('图库保存失败')
    }
  } catch (e) {
    discardImage(p.path)
    throw e
  }
}
export async function importAlbum() {
  try {
    const paths = await choose(9)
    let bad = 0
    for (const path of paths) {
      wx.showLoading({ title: '正在导入', mask: true })
      try {
        await importPhoto(path)
      } catch {
        bad++
      }
    }
    wx.hideLoading()
    if (paths.length)
      toast(bad ? bad + ' 张失败，请检查格式与空间' : '已导入 ' + paths.length + ' 张')
  } catch {
    wx.hideLoading()
    toast('请检查相册访问权限')
  }
}
export async function permission() {
  try {
    const setting = await wx.getSetting({})
    if (setting.authSetting['scope.writePhotosAlbum'] === true) return true
    if (setting.authSetting['scope.writePhotosAlbum'] === undefined) {
      await wx.authorize({ scope: 'scope.writePhotosAlbum' })
      return true
    }
  } catch {}
  const r = await wx.showModal({
    title: '需要保存到相册的权限',
    content: '请在设置中允许写入相册，再继续导出。',
    confirmText: '去设置',
  })
  if (!r.confirm) return false
  return !!(await wx.openSetting({})).authSetting['scope.writePhotosAlbum']
}
function exportPath(name: string) {
  const dir = local('exports')
  try {
    fs.accessSync(dir)
  } catch {
    fs.mkdirSync(dir)
  }
  return dir + '/' + name
}

// 单独写入临时副本，写入中断时仍可保存 Canvas 原始输出。
export function prepareImage(path: string, name: string, meta?: Meta) {
  const filePath = exportPath(name)
  if (meta && /\.jpg$/i.test(name)) {
    try {
      const source = read(path)
      const encoded = writeExif(source, meta)
      if (encoded !== source) {
        fs.writeFileSync(filePath, encoded)
        return filePath
      }
    } catch {}
    discardImage(filePath)
    return path
  }
  fs.copyFileSync(path, filePath)
  return filePath
}
export function discardImage(path: string) {
  try {
    fs.unlinkSync(path)
  } catch {}
}
export async function save(path: string, name: string, meta?: Meta) {
  let filePath = path
  try {
    filePath = prepareImage(path, name, meta)
  } catch {}
  try {
    await wx.saveImageToPhotosAlbum({ filePath })
  } finally {
    if (filePath !== path) discardImage(filePath)
  }
}
export function shareImage(path: string) {
  return new Promise<boolean>((resolve) => {
    const fail = (e: { errMsg?: string }) => {
      if (!/cancel/i.test(e.errMsg || '')) toast('分享失败，请重试')
      resolve(false)
    }
    try {
      if (
        typeof wx.showShareImageMenu === 'function' &&
        (!wx.canIUse || wx.canIUse('showShareImageMenu'))
      ) {
        wx.showShareImageMenu({ path, success: () => resolve(true), fail })
      } else {
        wx.previewImage({
          urls: [path],
          success: () => {
            toast('长按图片转发')
            resolve(true)
          },
          fail,
        })
      }
    } catch {
      fail({})
    }
  })
}
export const http: HttpAdapter = {
  request: (url, method, token, data, binary) =>
    new Promise((resolve, reject) => {
      wx.request({
        url,
        method,
        data: data as ArrayBuffer,
        header: {
          'content-type': method === 'PUT' ? 'application/octet-stream' : 'application/json',
          ...(token ? { Authorization: 'Bearer ' + token } : {}),
        },
        responseType: binary ? 'arraybuffer' : 'text',
        timeout: 60000,
        success: (r) =>
          r.statusCode >= 200 && r.statusCode < 300
            ? resolve(r.data)
            : reject(Error('桌面端拒绝请求')),
        fail: () => reject(Error('无法连接桌面端')),
      })
    }),
}
