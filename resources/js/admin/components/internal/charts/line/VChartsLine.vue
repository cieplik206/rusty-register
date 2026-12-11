<!-- `v-charts-line`, ported from resources/views/admin/components/charts/line.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VChartsLine',
    props: {
        labels: {
            type: Array, 
            default: [],
        },

        datasets: {
            type: Array, 
            default: true,
        },

        aspectRatio: {
            type: Number, 
            default: 3.23,
        },
    },

    data() {
        return {
            chart: undefined,
        }
    },

    mounted() {
        this.prepare();
    },

    methods: {
        prepare() {
            if (this.chart) {
                this.chart.destroy();
            }

            this.chart = new Chart(document.getElementById(this.$.uid + '_chart'), {
                type: 'line',

                data: {
                    labels: this.labels,

                    datasets: this.datasets,
                },

                options: {
                    aspectRatio: this.aspectRatio,

                    plugins: {
                        legend: {
                            display: false
                        },


                    },

                    scales: {
                        x: {
                            beginAtZero: true,

                            border: {
                                dash: [8, 4],
                            }
                        },

                        y: {
                            beginAtZero: true,
                            border: {
                                dash: [8, 4],
                            }
                        }
                    }
                }
            });
        }
    }
})
</script>

<template>
    <canvas
        :id="$.uid + '_chart'"
        class="flex w-full items-end"
        :style="'aspect-ratio:' + aspectRatio + '/1'"
    ></canvas>
</template>
