/** Chart.js, which the dashboard and reporting charts reach as `window.Chart`. */
import { Chart, registerables } from 'chart.js'

Chart.register(...registerables)

declare global {
    var Chart: typeof import('chart.js').Chart
}

window.Chart = Chart

export default Chart
