import { db, queue, inset, theme, toast } from '../../services/store'
import { diagnostics } from '../../core/diagnostics'
import { fs, local } from '../../services/media'
Page({
  data: { ...inset(), theme: theme(), count: db.state.photos.length },
  onShow() {
    this.setData({ theme: theme(), count: db.state.photos.length })
  },
  toggle() {
    db.state.dark = !db.state.dark
    db.save()
    this.setData({ theme: theme() })
  },
  clean() {
    const dir = local('exports')
    let n = 0
    try {
      if (fs.readdirSync(wx.env.USER_DATA_PATH).includes('exports'))
        for (const f of fs.readdirSync(dir)) {
          fs.unlinkSync(dir + '/' + f)
          n++
        }
      const used = [
        db.state.style,
        ...db.state.presets.map((p) => p.style),
        ...db.state.photos.map((p) => p.override),
      ].map((t) => t?.png)
      for (const f of fs.readdirSync(wx.env.USER_DATA_PATH))
        if (/^mark-\d+\.png$/.test(f) && !used.includes(local(f))) {
          fs.unlinkSync(local(f))
          n++
        }
      toast('已清理 ' + n + ' 个缓存文件')
    } catch {
      toast('部分文件未能清理')
    }
  },
  copy() {
    wx.setClipboardData({
      data: diagnostics({ count: this.data.count, queue: queue().length, dark: db.state.dark }),
      fail: () => toast('复制失败，请重试'),
    })
  },
  back() {
    wx.navigateBack()
  },
})
