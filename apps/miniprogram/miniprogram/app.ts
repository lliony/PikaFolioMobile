import { recover } from './services/deviceBodies'
import { usageActive, usageFlush, usageReady } from './services/usage'
App({
  onLaunch() {
    recover()
    usageReady()
  },
  onShow() {
    usageActive()
  },
  onHide() {
    usageFlush()
  },
})
