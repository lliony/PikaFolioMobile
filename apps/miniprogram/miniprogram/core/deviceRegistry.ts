import { Rect } from './types'
export type ScreenRect = Rect & { radius: number }
export type Family = 'phone' | 'camera'
interface View {
  asset: string
  screenRect: ScreenRect
  finish?: string
}
interface Device extends View {
  id: string
  brand: string
  name: string
  keywords: string[]
  family?: string
  manual?: boolean
  finishes?: View[]
  flipAsset?: string
  flipScreenRect?: ScreenRect
}
// 冻结快照，每行一个机型。测试与 assets/devices/cameras.json 逐字段比对。
// prettier-ignore
export const registry: Device[] = [
  {"id":"pikafolio-camera","brand":"PikaFolio","name":"Generic Camera","keywords":["PikaFolio Camera"],"asset":"pikafolio-camera.png","screenRect":{"x":0.12,"y":0.334483,"w":0.531111,"h":0.537931,"radius":0.008}},
  {"id":"pikafolio-phone","brand":"PikaFolio","name":"Generic Phone","family":"phone","keywords":["PikaFolio Phone"],"asset":"pikafolio-phone.png","screenRect":{"x":0.060465,"y":0.030233,"w":0.87907,"h":0.939535,"radius":0.111111}},
  {"id":"fujifilm-x100vi","brand":"Fujifilm","name":"X100VI","keywords":[],"asset":"fujifilm-x100vi.png","screenRect":{"x":0.115556,"y":0.337736,"w":0.481111,"h":0.55283,"radius":0.006826},"flipAsset":"fujifilm-x100vi-flip.png","flipScreenRect":{"x":0.1133,"y":0.5385,"w":0.5411,"h":0.4291,"radius":0.008},"finish":"silver","finishes":[{"finish":"black","asset":"fujifilm-x100vi-black.png","screenRect":{"x":0.124419,"y":0.341615,"w":0.45814,"h":0.548654,"radius":0.007547}}]},
  {"id":"fujifilm-xt5","brand":"Fujifilm","name":"X-T5","keywords":[],"asset":"fujifilm-xt5.png","screenRect":{"x":0.152222,"y":0.449664,"w":0.447778,"h":0.456376,"radius":0.007353},"flipAsset":"fujifilm-xt5-flip.png","flipScreenRect":{"x":0.0944,"y":0.6289,"w":0.57,"h":0.3396,"radius":0.008},"finish":"silver","finishes":[{"finish":"black","asset":"fujifilm-xt5-black.png","screenRect":{"x":0.156977,"y":0.451724,"w":0.455814,"h":0.451724,"radius":0.007634}}]},
  {"id":"sony-a7c2","brand":"Sony","name":"α7C II","keywords":["A7C II","ILCE-7CM2"],"asset":"sony-a7c2.png","screenRect":{"x":0.18,"y":0.315992,"w":0.477778,"h":0.599229,"radius":0.006431},"flipAsset":"sony-a7c2-flip.png","flipScreenRect":{"x":0.0267,"y":0.4066,"w":0.3677,"h":0.5394,"radius":0.008},"finish":"silver","finishes":[{"finish":"black","asset":"sony-a7c2-black.png","screenRect":{"x":0.173256,"y":0.348195,"w":0.461628,"h":0.566879,"radius":0.007491}}]},
  {"id":"sony-a7m4","brand":"Sony","name":"α7 IV","keywords":["A7M4","A7 IV","ILCE-7M4"],"asset":"sony-a7m4.png","screenRect":{"x":0.1505,"y":0.4443,"w":0.4755,"h":0.4689,"radius":0.008},"flipAsset":"sony-a7m4-flip.png","flipScreenRect":{"x":0.0271,"y":0.4483,"w":0.3792,"h":0.5,"radius":0.008}},
  {"id":"sony-zve10","brand":"Sony","name":"ZV-E10","keywords":[],"asset":"sony-zve10.png","screenRect":{"x":0.172142,"y":0.270588,"w":0.477004,"h":0.621176,"radius":0.007576},"flipAsset":"sony-zve10-flip.png","flipScreenRect":{"x":0.027,"y":0.3922,"w":0.3622,"h":0.5512,"radius":0.008},"finish":"black","finishes":[{"finish":"white","asset":"sony-zve10-white.png","screenRect":{"x":0.193333,"y":0.213166,"w":0.475,"h":0.667712,"radius":0.00939}}]},
  {"id":"ricoh-gr3","brand":"Ricoh","name":"GR III","keywords":["GR3"],"asset":"ricoh-gr3.png","screenRect":{"x":0.0317,"y":0.1776,"w":0.6834,"h":0.7741,"radius":0.008}},
  {"id":"leica-m11","brand":"Leica","name":"M11","keywords":[],"asset":"leica-m11.png","screenRect":{"x":0.282222,"y":0.32874,"w":0.427778,"h":0.503937,"radius":0.003906},"finish":"black","finishes":[{"finish":"silver","asset":"leica-m11-silver.png","screenRect":{"x":0.282558,"y":0.321862,"w":0.425581,"h":0.493927,"radius":0.004098}},{"finish":"glossBlack","asset":"leica-m11-gloss-black.png","screenRect":{"x":0.277907,"y":0.321212,"w":0.434884,"h":0.50101,"radius":0.004032}}]},
  {"id":"nikon-zf","brand":"Nikon","name":"Z f","keywords":[],"asset":"nikon-zf.png","screenRect":{"x":0.158889,"y":0.476431,"w":0.43,"h":0.434343,"radius":0.003876},"flipAsset":"nikon-zf-flip.png","flipScreenRect":{"x":0.0271,"y":0.3979,"w":0.3832,"h":0.5464,"radius":0.008},"finish":"silver","finishes":[{"finish":"black","asset":"nikon-zf-black.png","screenRect":{"x":0.144377,"y":0.492239,"w":0.433131,"h":0.419069,"radius":0.005291}}]},
  {"id":"canon-r5","brand":"Canon","name":"EOS R5","keywords":["R5"],"asset":"canon-r5.png","screenRect":{"x":0.1056,"y":0.4085,"w":0.54,"h":0.5534,"radius":0.008},"flipAsset":"canon-r5-flip.png","flipScreenRect":{"x":0.0272,"y":0.5299,"w":0.3795,"h":0.4261,"radius":0.008}},
  {"id":"sony-a1m2","brand":"Sony","name":"α1 II","keywords":["ILCE-1M2","A1M2"],"asset":"sony-a1m2.png","screenRect":{"x":0.14,"y":0.423077,"w":0.472222,"h":0.455128,"radius":0.007042}},
  {"id":"sony-a9m3","brand":"Sony","name":"α9 III","keywords":["ILCE-9M3","A9M3"],"asset":"sony-a9m3.png","screenRect":{"x":0.138889,"y":0.426966,"w":0.473333,"h":0.455859,"radius":0.007042}},
  {"id":"sony-a7rm5","brand":"Sony","name":"α7R V","keywords":["ILCE-7RM5","A7RM5"],"asset":"sony-a7rm5.png","screenRect":{"x":0.136667,"y":0.425361,"w":0.472222,"h":0.454254,"radius":0.007067}},
  {"id":"sony-a7sm3","brand":"Sony","name":"α7S III","keywords":["ILCE-7SM3","A7SM3"],"asset":"sony-a7sm3.png","screenRect":{"x":0.17,"y":0.464342,"w":0.431111,"h":0.461173,"radius":0.006873}},
  {"id":"sony-a7cr","brand":"Sony","name":"α7CR","keywords":["ILCE-7CR"],"asset":"sony-a7cr.png","screenRect":{"x":0.173333,"y":0.348884,"w":0.462222,"h":0.565923,"radius":0.007168}},
  {"id":"sony-zve1","brand":"Sony","name":"ZV-E1","keywords":[],"asset":"sony-zve1.png","screenRect":{"x":0.178889,"y":0.276892,"w":0.474444,"h":0.569721,"radius":0.005245},"finish":"black","finishes":[{"finish":"white","asset":"sony-zve1-white.png","screenRect":{"x":0.181667,"y":0.279762,"w":0.47,"h":0.5625,"radius":0.010582}}]},
  {"id":"fujifilm-xh2s","brand":"Fujifilm","name":"X-H2S","keywords":[],"asset":"fujifilm-xh2s.png","screenRect":{"x":0.137647,"y":0.471088,"w":0.461176,"h":0.455782,"radius":0.005597}},
  {"id":"fujifilm-xh2","brand":"Fujifilm","name":"X-H2","keywords":[],"asset":"fujifilm-xh2.png","screenRect":{"x":0.13875,"y":0.47027,"w":0.46,"h":0.454054,"radius":0.005952}},
  {"id":"fujifilm-xs20","brand":"Fujifilm","name":"X-S20","keywords":[],"asset":"fujifilm-xs20.png","screenRect":{"x":0.165556,"y":0.426573,"w":0.46,"h":0.486014,"radius":0.007194}},
  {"id":"fujifilm-xt50","brand":"Fujifilm","name":"X-T50","keywords":[],"asset":"fujifilm-xt50.png","screenRect":{"x":0.148889,"y":0.438261,"w":0.474444,"h":0.481739,"radius":0.005415},"finish":"black","finishes":[{"finish":"charcoal","asset":"fujifilm-xt50-charcoal.png","screenRect":{"x":0.148837,"y":0.437158,"w":0.475581,"h":0.484517,"radius":0.007519}},{"finish":"silver","asset":"fujifilm-xt50-silver.png","screenRect":{"x":0.148837,"y":0.437158,"w":0.475581,"h":0.484517,"radius":0.007519}}]},
  {"id":"fujifilm-xm5","brand":"Fujifilm","name":"X-M5","keywords":[],"asset":"fujifilm-xm5.png","screenRect":{"x":0.167778,"y":0.261628,"w":0.536667,"h":0.645349,"radius":0.006006},"finish":"black","finishes":[{"finish":"silver","asset":"fujifilm-xm5-silver.png","screenRect":{"x":0.167442,"y":0.260163,"w":0.538372,"h":0.648374,"radius":0.00627}}]},
  {"id":"fujifilm-xe5","brand":"Fujifilm","name":"X-E5","keywords":[],"asset":"fujifilm-xe5.png","screenRect":{"x":0.118889,"y":0.297189,"w":0.474444,"h":0.60241,"radius":0.006667},"finish":"black","finishes":[{"finish":"silver","asset":"fujifilm-xe5-silver.png","screenRect":{"x":0.118605,"y":0.298319,"w":0.475581,"h":0.60084,"radius":0.006993}}]},
  {"id":"canon-r5m2","brand":"Canon","name":"EOS R5 Mark II","keywords":["R5 Mark II","R5M2"],"asset":"canon-r5m2.png","screenRect":{"x":0.1325,"y":0.460899,"w":0.48625,"h":0.430948,"radius":0.007722}},
  {"id":"canon-r6m2","brand":"Canon","name":"EOS R6 Mark II","keywords":["R6 Mark II","R6M2"],"asset":"canon-r6m2.png","screenRect":{"x":0.1425,"y":0.47708,"w":0.4475,"h":0.404075,"radius":0.008403}},
  {"id":"canon-r8","brand":"Canon","name":"EOS R8","keywords":["R8"],"asset":"canon-r8.png","screenRect":{"x":0.15125,"y":0.442804,"w":0.4725,"h":0.46679,"radius":0.007905}},
  {"id":"nikon-z9","brand":"Nikon","name":"Z 9","keywords":[],"asset":"nikon-z9.png","screenRect":{"x":0.142222,"y":0.416667,"w":0.422222,"h":0.291667,"radius":0.005952}},
  {"id":"nikon-z8","brand":"Nikon","name":"Z 8","keywords":[],"asset":"nikon-z8.png","screenRect":{"x":0.148889,"y":0.495714,"w":0.426667,"h":0.364286,"radius":0.005882}},
  {"id":"nikon-z6iii","brand":"Nikon","name":"Z6III","keywords":[],"asset":"nikon-z6iii.png","screenRect":{"x":0.148889,"y":0.457278,"w":0.457778,"h":0.436709,"radius":0.007246}},
  {"id":"nikon-z5ii","brand":"Nikon","name":"Z5II","keywords":[],"asset":"nikon-z5ii.png","screenRect":{"x":0.15,"y":0.466872,"w":0.475556,"h":0.440678,"radius":0.006993}},
  {"id":"apple-iphone12","family":"phone","brand":"Apple","name":"iPhone 12","keywords":[],"asset":"apple-iphone12.png","screenRect":{"x":0.078717,"y":0.040724,"w":0.833819,"h":0.92911,"radius":0.122378},"finish":"blue","finishes":[{"finish":"black","asset":"apple-iphone12-black.png","screenRect":{"x":0.078717,"y":0.040724,"w":0.833819,"h":0.92911,"radius":0.122378}},{"finish":"white","asset":"apple-iphone12-white.png","screenRect":{"x":0.078717,"y":0.040724,"w":0.833819,"h":0.92911,"radius":0.122378}}]},
  {"id":"apple-iphone12-pro-max","family":"phone","brand":"Apple","name":"iPhone 12 Pro Max","keywords":[],"asset":"apple-iphone12-pro-max.png","screenRect":{"x":0.07754,"y":0.038567,"w":0.839572,"h":0.932507,"radius":0.124204},"finish":"graphite","finishes":[{"finish":"silver","asset":"apple-iphone12-pro-max-silver.png","screenRect":{"x":0.07754,"y":0.038567,"w":0.839572,"h":0.932507,"radius":0.124204}}]},
  {"id":"apple-iphone13-mini","family":"phone","brand":"Apple","name":"iPhone 13 mini","keywords":[],"asset":"apple-iphone13-mini.png","screenRect":{"x":0.085714,"y":0.043333,"w":0.819048,"h":0.925,"radius":0.124031},"finish":"blue","finishes":[{"finish":"pink","asset":"apple-iphone13-mini-pink.png","screenRect":{"x":0.085714,"y":0.043333,"w":0.819048,"h":0.925,"radius":0.124031}}]},
  {"id":"apple-iphone13","family":"phone","brand":"Apple","name":"iPhone 13","keywords":[],"asset":"apple-iphone13.png","screenRect":{"x":0.081395,"y":0.042232,"w":0.831395,"h":0.927602,"radius":0.122378},"finish":"blue","finishes":[{"finish":"pink","asset":"apple-iphone13-pink.png","screenRect":{"x":0.081395,"y":0.042232,"w":0.831395,"h":0.927602,"radius":0.122378}}]},
  {"id":"apple-iphone13-pro","family":"phone","brand":"Apple","name":"iPhone 13 Pro","keywords":[],"asset":"apple-iphone13-pro.png","screenRect":{"x":0.080925,"y":0.042042,"w":0.82948,"h":0.926426,"radius":0.121951},"finish":"graphite","finishes":[{"finish":"silver","asset":"apple-iphone13-pro-silver.png","screenRect":{"x":0.080925,"y":0.042042,"w":0.82948,"h":0.926426,"radius":0.121951}}]},
  {"id":"apple-iphone14","family":"phone","brand":"Apple","name":"iPhone 14","keywords":[],"asset":"apple-iphone14.png","screenRect":{"x":0.071264,"y":0.034884,"w":0.852874,"h":0.930233,"radius":0.123989},"finish":"midnight","finishes":[{"finish":"blue","asset":"apple-iphone14-blue.png","screenRect":{"x":0.071264,"y":0.034884,"w":0.852874,"h":0.930233,"radius":0.123989}}]},
  {"id":"apple-iphone14-pro","family":"phone","brand":"Apple","name":"iPhone 14 Pro","keywords":[],"asset":"apple-iphone14-pro.png","screenRect":{"x":0.060748,"y":0.02907,"w":0.876168,"h":0.940698,"radius":0.133333},"finish":"spaceBlack","finishes":[{"finish":"silver","asset":"apple-iphone14-pro-silver.png","screenRect":{"x":0.060748,"y":0.02907,"w":0.876168,"h":0.940698,"radius":0.133333}}]},
  {"id":"apple-iphone14-pro-max","family":"phone","brand":"Apple","name":"iPhone 14 Pro Max","keywords":[],"asset":"apple-iphone14-pro-max.png","screenRect":{"x":0.056338,"y":0.027907,"w":0.882629,"h":0.944186,"radius":0.12234},"finish":"spaceBlack","finishes":[{"finish":"silver","asset":"apple-iphone14-pro-max-silver.png","screenRect":{"x":0.056338,"y":0.027907,"w":0.882629,"h":0.944186,"radius":0.12234}}]},
  {"id":"apple-iphone15","family":"phone","brand":"Apple","name":"iPhone 15","keywords":[],"asset":"apple-iphone15.png","screenRect":{"x":0.069124,"y":0.033721,"w":0.857143,"h":0.932558,"radius":0.134409},"finish":"black","finishes":[{"finish":"blue","asset":"apple-iphone15-blue.png","screenRect":{"x":0.069124,"y":0.033721,"w":0.857143,"h":0.932558,"radius":0.134409}}]},
  {"id":"apple-iphone15-plus","family":"phone","brand":"Apple","name":"iPhone 15 Plus","keywords":[],"asset":"apple-iphone15-plus.png","screenRect":{"x":0.062791,"y":0.031395,"w":0.869767,"h":0.937209,"radius":0.122995},"finish":"black","finishes":[{"finish":"blue","asset":"apple-iphone15-plus-blue.png","screenRect":{"x":0.062791,"y":0.031395,"w":0.869767,"h":0.937209,"radius":0.122995}}]},
  {"id":"apple-iphone15-pro","family":"phone","brand":"Apple","name":"iPhone 15 Pro","keywords":[],"asset":"apple-iphone15-pro.png","screenRect":{"x":0.056338,"y":0.026744,"w":0.884977,"h":0.946512,"radius":0.140584},"finish":"blackTi","finishes":[{"finish":"naturalTi","asset":"apple-iphone15-pro-naturalti.png","screenRect":{"x":0.056338,"y":0.026744,"w":0.884977,"h":0.946512,"radius":0.140584}}]},
  {"id":"apple-iphone15-pro-max","family":"phone","brand":"Apple","name":"iPhone 15 Pro Max","keywords":[],"asset":"apple-iphone15-pro-max.png","screenRect":{"x":0.051887,"y":0.024419,"w":0.893868,"h":0.95,"radius":0.126649},"finish":"blackTi","finishes":[{"finish":"naturalTi","asset":"apple-iphone15-pro-max-naturalti.png","screenRect":{"x":0.051887,"y":0.024419,"w":0.893868,"h":0.95,"radius":0.126649}}]},
  {"id":"apple-iphone16","family":"phone","brand":"Apple","name":"iPhone 16","keywords":[],"asset":"apple-iphone16.png","screenRect":{"x":0.069284,"y":0.033721,"w":0.859122,"h":0.931395,"radius":0.13172},"finish":"black","finishes":[{"finish":"ultramarine","asset":"apple-iphone16-ultramarine.png","screenRect":{"x":0.069284,"y":0.033721,"w":0.859122,"h":0.931395,"radius":0.13172}}]},
  {"id":"apple-iphone16-plus","family":"phone","brand":"Apple","name":"iPhone 16 Plus","keywords":[],"asset":"apple-iphone16-plus.png","screenRect":{"x":0.062791,"y":0.030233,"w":0.869767,"h":0.938372,"radius":0.120321},"finish":"black","finishes":[{"finish":"ultramarine","asset":"apple-iphone16-plus-ultramarine.png","screenRect":{"x":0.062791,"y":0.030233,"w":0.869767,"h":0.938372,"radius":0.120321}}]},
  {"id":"apple-iphone16-pro","family":"phone","brand":"Apple","name":"iPhone 16 Pro","keywords":[],"asset":"apple-iphone16-pro.png","screenRect":{"x":0.052133,"y":0.024419,"w":0.893365,"h":0.951163,"radius":0.140584},"finish":"blackTi","finishes":[{"finish":"naturalTi","asset":"apple-iphone16-pro-naturalti.png","screenRect":{"x":0.052133,"y":0.024419,"w":0.893365,"h":0.951163,"radius":0.140584}}]},
  {"id":"apple-iphone16-pro-max","family":"phone","brand":"Apple","name":"iPhone 16 Pro Max","keywords":[],"asset":"apple-iphone16-pro-max.png","screenRect":{"x":0.047619,"y":0.022093,"w":0.902381,"h":0.955814,"radius":0.129288},"finish":"blackTi","finishes":[{"finish":"naturalTi","asset":"apple-iphone16-pro-max-naturalti.png","screenRect":{"x":0.047619,"y":0.022093,"w":0.902381,"h":0.955814,"radius":0.129288}}]},
  {"id":"samsung-s24","family":"phone","brand":"Samsung","name":"Galaxy S24","keywords":["S24","SM-S921B","SM-S921U","SM-S921U1","SM-S921W","SM-S921N","SM-S9210"],"asset":"samsung-s24.png","screenRect":{"x":0.060465,"y":0.02907,"w":0.874419,"h":0.94186,"radius":0.098404},"finish":"black","finishes":[{"finish":"violet","asset":"samsung-s24-violet.png","screenRect":{"x":0.060465,"y":0.02907,"w":0.874419,"h":0.94186,"radius":0.098404}}]},
  {"id":"samsung-s24-plus","family":"phone","brand":"Samsung","name":"Galaxy S24+","keywords":["S24+","Galaxy S24 Plus","SM-S926B","SM-S926U","SM-S926U1","SM-S926W","SM-S926N","SM-S9260"],"asset":"samsung-s24-plus.png","screenRect":{"x":0.058411,"y":0.027907,"w":0.880841,"h":0.945349,"radius":0.090186},"finish":"black","finishes":[{"finish":"violet","asset":"samsung-s24-plus-violet.png","screenRect":{"x":0.058411,"y":0.027907,"w":0.880841,"h":0.945349,"radius":0.090186}}]},
  {"id":"samsung-s24-ultra","family":"phone","brand":"Samsung","name":"Galaxy S24 Ultra","keywords":["S24 Ultra","SM-S928B","SM-S928U","SM-S928U1","SM-S928W","SM-S928N","SM-S9280"],"asset":"samsung-s24-ultra.png","screenRect":{"x":0.0625,"y":0.02907,"w":0.868056,"h":0.94186,"radius":0.008},"finish":"blackTi","finishes":[{"finish":"grayTi","asset":"samsung-s24-ultra-grayti.png","screenRect":{"x":0.0625,"y":0.02907,"w":0.868056,"h":0.94186,"radius":0.008}}]},
  {"id":"samsung-s25","family":"phone","brand":"Samsung","name":"Galaxy S25","keywords":["S25","SM-S931B","SM-S931U","SM-S931U1","SM-S931W","SM-S931N","SM-S9310"],"asset":"samsung-s25.png","screenRect":{"x":0.058275,"y":0.02907,"w":0.878788,"h":0.94186,"radius":0.098143},"finish":"navy","finishes":[{"finish":"silver","asset":"samsung-s25-silver.png","screenRect":{"x":0.058275,"y":0.02907,"w":0.878788,"h":0.94186,"radius":0.098143}}]},
  {"id":"samsung-s25-plus","family":"phone","brand":"Samsung","name":"Galaxy S25+","keywords":["S25+","Galaxy S25 Plus","SM-S936B","SM-S936U","SM-S936U1","SM-S936W","SM-S936N","SM-S9360"],"asset":"samsung-s25-plus.png","screenRect":{"x":0.053864,"y":0.026744,"w":0.885246,"h":0.946512,"radius":0.092593},"finish":"navy","finishes":[{"finish":"icyBlue","asset":"samsung-s25-plus-icyblue.png","screenRect":{"x":0.053864,"y":0.026744,"w":0.885246,"h":0.946512,"radius":0.092593}}]},
  {"id":"samsung-s25-ultra","family":"phone","brand":"Samsung","name":"Galaxy S25 Ultra","keywords":["S25 Ultra","SM-S938B","SM-S938U","SM-S938U1","SM-S938W","SM-S938N","SM-S9380"],"asset":"samsung-s25-ultra.png","screenRect":{"x":0.051765,"y":0.026744,"w":0.891765,"h":0.948837,"radius":0.047493},"finish":"blackTi","finishes":[{"finish":"silverTi","asset":"samsung-s25-ultra-silverti.png","screenRect":{"x":0.051765,"y":0.026744,"w":0.891765,"h":0.948837,"radius":0.047493}},{"finish":"silverBlueTi","asset":"samsung-s25-ultra-silverblueti.png","screenRect":{"x":0.051765,"y":0.026744,"w":0.891765,"h":0.948837,"radius":0.047493}}]},
  {"id":"xiaomi-15-ultra","family":"phone","brand":"Xiaomi","name":"Xiaomi 15 Ultra","keywords":["15 Ultra"],"asset":"xiaomi-15-ultra.png","screenRect":{"x":0.046005,"y":0.022093,"w":0.903148,"h":0.953488,"radius":0.085791}},
  {"id":"huawei-pura80-ultra","family":"phone","brand":"Huawei","name":"Pura 80 Ultra","keywords":[],"asset":"huawei-pura80-ultra.png","screenRect":{"x":0.034483,"y":0.016279,"w":0.926108,"h":0.966279,"radius":0.12234}},
  {"id":"huawei-mate70-pro","family":"phone","brand":"Huawei","name":"Mate 70 Pro","keywords":[],"asset":"huawei-mate70-pro.png","screenRect":{"x":0.038186,"y":0.019767,"w":0.923628,"h":0.961628,"radius":0.116279}},
  {"id":"xiaomi-13-ultra","family":"phone","brand":"Xiaomi","name":"Xiaomi 13 Ultra","keywords":["13 Ultra"],"asset":"xiaomi-13-ultra.png","screenRect":{"x":0.041769,"y":0.024419,"w":0.918919,"h":0.951163,"radius":0.074866}},
  {"id":"insta360-x3","family":"insta","brand":"Insta360","name":"X3","keywords":[],"asset":"insta360-x3.png","screenRect":{"x":0.116667,"y":0.361628,"w":0.755556,"h":0.430233,"radius":0.007353}},
  {"id":"insta360-x4","family":"insta","brand":"Insta360","name":"X4","keywords":[],"asset":"insta360-x4.png","screenRect":{"x":0.138973,"y":0.37093,"w":0.716012,"h":0.432558,"radius":0.004219}},
  {"id":"insta360-x4-air","family":"insta","brand":"Insta360","name":"X4 Air","keywords":[],"asset":"insta360-x4-air.png","screenRect":{"x":0.148876,"y":0.382558,"w":0.688202,"h":0.384884,"radius":0.004082},"finish":"black","finishes":[{"finish":"white","asset":"insta360-x4-air-white.png","screenRect":{"x":0.151261,"y":0.382558,"w":0.686275,"h":0.384884,"radius":0.004082}}]},
  {"id":"insta360-x5","family":"insta","brand":"Insta360","name":"X5","keywords":[],"asset":"insta360-x5.png","screenRect":{"x":0.136778,"y":0.367442,"w":0.729483,"h":0.433721,"radius":0.008333},"finish":"black","finishes":[{"finish":"white","asset":"insta360-x5-white.png","screenRect":{"x":0.139394,"y":0.365116,"w":0.724242,"h":0.436047,"radius":0.008368}}]},
  {"id":"insta360-ace-pro","family":"insta","brand":"Insta360","name":"Ace Pro","keywords":[],"asset":"insta360-ace-pro.png","screenRect":{"x":0.186047,"y":0.283871,"w":0.694186,"h":0.574194,"radius":0.039326}},
  {"id":"insta360-ace-pro-2","family":"insta","brand":"Insta360","name":"Ace Pro 2","keywords":[],"asset":"insta360-ace-pro-2.png","screenRect":{"x":0.181395,"y":0.254457,"w":0.703488,"h":0.617504,"radius":0.028871}},
  {"id":"insta360-go-ultra","family":"insta","brand":"Insta360","name":"GO Ultra","keywords":[],"asset":"insta360-go-ultra.png","screenRect":{"x":0.12093,"y":0.238983,"w":0.738372,"h":0.661017,"radius":0.107692},"finish":"white","finishes":[{"finish":"black","asset":"insta360-go-ultra-black.png","screenRect":{"x":0.156295,"y":0.053488,"w":0.714906,"h":0.352326,"radius":0.105611}}]},
  {"id":"dji-360","family":"dji","brand":"DJI","name":"Osmo 360","keywords":["360"],"asset":"dji-360.png","screenRect":{"x":0.140867,"y":0.511628,"w":0.71517,"h":0.303488,"radius":0.022989}},
  {"id":"dji-action-3","family":"dji","brand":"DJI","name":"Osmo Action 3","keywords":["Action 3"],"asset":"dji-action-3.png","screenRect":{"x":0.176744,"y":0.191257,"w":0.70814,"h":0.624772,"radius":0.005831}},
  {"id":"dji-action-4","family":"dji","brand":"DJI","name":"Osmo Action 4","keywords":["Action 4"],"asset":"dji-action-4.png","screenRect":{"x":0.177907,"y":0.183486,"w":0.710465,"h":0.633028,"radius":0.005797}},
  {"id":"dji-action-5-pro","family":"dji","brand":"DJI","name":"Osmo Action 5 Pro","keywords":["Action 5 Pro"],"asset":"dji-action-5-pro.png","screenRect":{"x":0.105814,"y":0.158182,"w":0.790698,"h":0.696364,"radius":0.028721}},
  {"id":"dji-action-6","family":"dji","brand":"DJI","name":"Osmo Action 6","keywords":["Action 6"],"asset":"dji-action-6.png","screenRect":{"x":0.126744,"y":0.190141,"w":0.752326,"h":0.644366,"radius":0.027322}},
  {"id":"dji-pocket-3","family":"dji","brand":"DJI","name":"Osmo Pocket 3","keywords":["Pocket 3"],"asset":"dji-pocket-3.png","screenRect":{"x":0.165939,"y":0.384884,"w":0.672489,"h":0.313953,"radius":0.032468}},
  {"id":"dji-nano","family":"dji","brand":"DJI","name":"Osmo Nano","keywords":["Nano"],"asset":"dji-nano.png","screenRect":{"x":0.131973,"y":0.54186,"w":0.736054,"h":0.354651,"radius":0.019672}},
  {"id":"insta360-go-3s","family":"insta","brand":"Insta360","name":"GO 3S","keywords":[],"asset":"insta360-go-3s.png","screenRect":{"x":0.11478,"y":0.075581,"w":0.759434,"h":0.283721,"radius":0.07377}},
  {"id":"insta360-ace","brand":"Insta360","family":"insta","name":"Ace","asset":"insta360-ace.png","keywords":[],"manual":true,"screenRect":{"x":0.1,"y":0.1,"w":0.8,"h":0.8,"radius":0}},
  {"id":"insta360-go-3","brand":"Insta360","family":"insta","name":"GO 3","asset":"insta360-go-3.png","keywords":[],"manual":true,"screenRect":{"x":0.1,"y":0.1,"w":0.8,"h":0.8,"radius":0}},
]

const normalized = (s: string) => s.toLowerCase().replace(/α/g, 'a').replace(/[\s-]/g, '')
export function matchDevice(model = '') {
  const key = normalized(model)
  return (
    registry.find((d) =>
      [d.name, ...d.keywords].some((s) => key === normalized(s) || key === normalized(d.brand + s)),
    ) || registry[0]
  )
}
export function viewName(d: Device, finish?: string, flip = false) {
  return d.finishes?.find((v) => v.finish === finish)?.asset || (flip && d.flipAsset) || d.asset
}
const finishes: Record<string, string> = {
  black: '黑色',
  white: '白色',
  silver: '银色',
  glossBlack: '亮黑',
  charcoal: '炭灰',
  pink: '粉色',
  blue: '蓝色',
  naturalTi: '原色钛',
  ultramarine: '群青',
  violet: '紫色',
  grayTi: '钛灰',
  icyBlue: '冰蓝',
  silverTi: '钛银',
  silverBlueTi: '钛银蓝',
  graphite: '石墨',
  midnight: '午夜色',
  spaceBlack: '深空黑',
  blackTi: '黑钛',
  navy: '海军蓝',
}
export const views = registry.flatMap((d) => {
  const family: Family = d.family === 'phone' ? 'phone' : 'camera'
  const entry = (v: View, suffix: string) => ({
    name: v.asset,
    rect: v.screenRect,
    base: d.asset,
    brand: d.brand,
    family,
    label:
      d.brand === 'PikaFolio'
        ? family === 'phone'
          ? '通用手机'
          : '通用相机'
        : d.brand + ' ' + d.name + ' · ' + (finishes[suffix] || suffix),
  })
  return [
    entry(d, d.finish || '基础'),
    ...(d.flipAsset && d.flipScreenRect
      ? [entry({ asset: d.flipAsset, screenRect: d.flipScreenRect }, '翻转')]
      : []),
    ...(d.finishes || []).map((v) => entry(v, v.finish!)),
  ]
})
export const installable = views.filter((v) => v.brand !== 'PikaFolio')
export function resolveDevice(
  model: string | undefined,
  selection: string | undefined,
  installed: { name: string; label: string; family: Family; rect: ScreenRect }[],
) {
  const name = selection || matchDevice(model).asset
  const local = installed.find((b) => b.name === name)
  const wanted = views.find((v) => v.name === name)
  const builtin = wanted?.brand === 'PikaFolio'
  const fallback = registry[wanted?.family === 'phone' ? 1 : 0]
  const body = local || (builtin && wanted) || views.find((v) => v.name === fallback.asset)!
  return {
    body,
    missing: local || builtin ? '' : name,
    label: local?.label || wanted?.label || '已删除的私有机身',
  }
}
