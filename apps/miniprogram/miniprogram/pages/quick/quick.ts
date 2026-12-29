import { db, queue, inset, theme, Input, Tap, ds, toast } from '../../services/store'
import { QuickTransfer, FileItem, batch } from '../../core/quickTransfer'
import { http, importPhoto, read } from '../../services/media'
import { output } from '../../services/canvas'
import { Photo, defaults, full, Delivery } from '../../core/types'
import { usageMark } from '../../services/usage'
let session = 0
let client: QuickTransfer | undefined
const modes: Delivery[] = ['original', 'rendered', 'preview']
Page({
  data: {
    ...inset(),
    theme: theme(),
    address: '',
    pin: '',
    code: '',
    state: '尚未连接',
    busy: false,
    upload: false,
    download: false,
    mode: 0,
    items: [] as FileItem[],
    photos: queue(),
    incoming: [] as string[],
    outgoing: queue().map((p) => p.id),
    history: db.state.history,
  },
  onLoad() {
    session++
    client = undefined
    this.setData({
      theme: theme(),
      photos: queue(),
      outgoing: queue().map((p) => p.id),
      history: db.state.history,
    })
  },
  onUnload() {
    session++
    client = undefined
  },
  input(e: Input) {
    this.setData({ [e.currentTarget.dataset.k]: e.detail.value })
  },
  async scan() {
    const active = session
    try {
      const r = await wx.scanCode({ scanType: ['qrCode'] })
      if (active !== session) return
      const address = r.result.split('#')[0]
      new QuickTransfer(http, r.result)
      const modal = await wx.showModal({
        title: '确认配对设备',
        content: address + '\n请核对桌面端地址。',
      })
      if (modal.confirm && active === session) {
        this.setData({ address, pin: '' })
        await this.connect(r.result)
      }
    } catch {
      toast('请扫描桌面端局域网配对码')
    }
  },
  pair() {
    return this.connect(this.data.address)
  },
  async connect(address: string) {
    const active = ++session
    client = undefined
    this.setData({
      busy: true,
      code: '',
      state: '正在配对',
      upload: false,
      download: false,
      items: [],
      incoming: [],
    })
    try {
      // 离页或重新配对后，旧会话不得再发分块请求或消费迟到的响应。
      const peer = new QuickTransfer(
        {
          async request(...args) {
            if (session !== active) throw Error('配对已结束')
            const result = await http.request(...args)
            if (session !== active) throw Error('配对已结束')
            return result
          },
        },
        address,
      )
      const code = await peer.pair(this.data.pin)
      if (session !== active) return
      client = peer
      this.setData({ code, pin: '', address: address.split('#')[0] })
      await this.refresh()
    } catch {
      if (session !== active) return
      this.setData({ state: '配对失败，请检查地址、PIN 和网络' })
    } finally {
      if (active === session) this.setData({ busy: false })
    }
  },
  async refresh() {
    const peer = client
    if (!peer) return
    this.setData({ busy: true })
    try {
      const { approved, upload, download } = await peer.status()
      const items = approved && download ? await peer.files() : []
      if (peer !== client) return
      this.setData({
        state: approved ? '已连接' : '请在桌面端批准，再刷新',
        upload: approved && upload,
        download: approved && download,
        items,
        incoming: items.map((f) => f.id),
      })
    } catch {
      if (peer !== client) return
      this.setData({ state: '刷新失败，请检查连接与桌面授权', upload: false, download: false })
    } finally {
      if (peer === client) this.setData({ busy: false })
    }
  },
  select(e: WechatMiniprogram.CustomEvent<{ value: string[] }>) {
    this.setData({ [e.currentTarget.dataset.k]: e.detail.value })
  },
  mode(e: Tap) {
    this.setData({ mode: +ds(e).i })
  },
  async transfer(e: Tap) {
    const peer = client,
      send = ds(e).k === 'send',
      mode = modes[this.data.mode]
    if (!peer || this.data.busy) return
    const { outgoing, incoming, photos, items } = this.data
    const selected = send
      ? photos.filter((p) => outgoing.includes(p.id))
      : items.filter((f) => incoming.includes(f.id))
    if (!selected.length) return toast('请先选择照片')
    this.setData({ busy: true })
    let done = 0
    const failed: string[] = []
    try {
      await batch<Photo | FileItem>(
        selected,
        async (item) => {
          if (peer !== client) throw Error()
          if ('path' in item) {
            await peer.upload(item.name, mode, async (m) => {
              if (m === 'original') return read(item.path)
              const preview = m === 'preview'
              const p = preview ? { ...item, crop: full, turn: 0 } : item
              const style = preview
                ? { ...defaults, frame: 'none' as const, caption: -1 }
                : item.override || db.state.style
              return read(
                await output(
                  { photos: [p], style },
                  preview ? Math.min(2048, Math.max(p.width, p.height)) : 4096,
                  'jpg',
                  preview ? 0.84 : 0.92,
                ),
              )
            })
          } else await importPhoto(await peer.download(item), item.name)
        },
        (item, ok) => {
          if (peer !== client) return
          if (!ok) failed.push(item.id)
          db.record((send ? '发送' : '接收') + ' · ' + item.name + ' · ' + (ok ? '完成' : '失败'))
          this.setData({
            history: db.state.history,
            state: '已处理 ' + ++done + ' / ' + selected.length,
          })
        },
      )
      if (peer !== client) return
      if (done - failed.length > 0) usageMark('transfer')
      this.setData({
        [send ? 'outgoing' : 'incoming']: failed,
        state: failed.length
          ? failed.length + ' 项失败，已保留供重试'
          : '传输完成 · ' + done + ' 张',
      })
    } finally {
      if (peer === client) this.setData({ busy: false })
    }
  },
  back() {
    wx.navigateBack()
  },
})
