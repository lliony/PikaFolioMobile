import { inset, ds, Tap } from '../../services/store'
Component({
  options: { styleIsolation: 'apply-shared' },
  properties: { active: String, count: Number },
  data: { bottom: inset().bottom },
  methods: {
    go(e: Tap) {
      const page = ds(e).page
      if (page !== this.data.active) wx.redirectTo({ url: '/pages/' + page + '/' + page })
    },
  },
})
