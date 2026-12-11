<!-- `v-reporting-sales-shipping-collected`, ported from resources/views/admin/reporting/sales/shipping-collected.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VReportingSalesShippingCollected',
    data() {
        return {
            report: [],

            isLoading: true,
        }
    },

    computed: {
        chartLabels() {
            return this.report.statistics.over_time.current.map(({ label }) => label);
        },

        chartDatasets() {
            return [{
                data: this.report.statistics.over_time.current.map(({ total }) => total),
                lineTension: 0.2,
                pointStyle: false,
                borderWidth: 2,
                borderColor: '#0E9CFF',
                backgroundColor: 'rgba(14, 156, 255, 0.3)',
                fill: true,
            }, {
                data: this.report.statistics.over_time.previous.map(({ total }) => total),
                lineTension: 0.2,
                pointStyle: false,
                borderWidth: 2,
                borderColor: '#34D399',
                backgroundColor: 'rgba(52, 211, 153, 0.3)',
                fill: true,
            }];
        }
    },

    mounted() {
        this.getStats({});

        this.$emitter.on('reporting-filter-updated', this.getStats);
    },

    methods: {
        getStats(filters) {
            this.isLoading = true;

            var filters = Object.assign({}, filters);

            filters.type = 'shipping-collected';

            this.$axios.get(`${$route('admin.reporting.sales.stats')}`, {
                    params: filters
                })
                .then(response => {
                    this.report = response.data;

                    this.isLoading = false;
                })
                .catch(error => {});
        }
    }
})
</script>

<template>
            <!-- Shimmer -->
            <template v-if="isLoading">
                <Shimmer name="reporting.sales.shipping-collected" />
    </template>

            <!-- Shipping Collected Section -->
            <template v-else>
                <div class="box-shadow relative flex-1 rounded-sm bg-white p-4 dark:bg-gray-900">
                    <!-- Header -->
                    <div class="mb-4 flex items-center justify-between">
                        <p class="text-base font-semibold text-gray-600 dark:text-white">
                            {{ $t('admin::app.reporting.sales.index.shipping-collected') }}
    </p>

                        <a
                            :href="$route('admin.reporting.sales.view', { 'type': 'shipping-collected' })"
                            class="cursor-pointer text-sm text-blue-600 transition-all hover:underline"
                        >
                            {{ $t('admin::app.reporting.sales.index.view-details') }}
    </a>
                    </div>

                    <!-- Content -->
                    <div class="grid gap-4">
                        <div class="flex justify-between gap-4">
                            <p class="text-3xl font-bold leading-9 text-gray-600 dark:text-gray-300">
                                {{ report.statistics.shipping_collected.formatted_total }}
                            </p>

                            <div class="flex items-center gap-0.5">
                                <span
                                    class="text-base text-emerald-500"
                                    :class="[report.statistics.shipping_collected.progress < 0 ? 'icon-down-stat text-red-500 dark:text-red-500!' : 'icon-up-stat text-emerald-500 dark:text-emerald-500!']"
                                ></span>

                                <p
                                    class="text-base text-emerald-500"
                                    :class="[report.statistics.shipping_collected.progress < 0 ?  'text-red-500' : 'text-emerald-500']"
                                >
                                    {{ Math.abs(report.statistics.shipping_collected.progress.toFixed(2)) }}%
                                </p>
                            </div>
                        </div>

                        <p class="text-base font-semibold text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.reporting.sales.index.shipping-collected-over-time') }}
    </p>

                        <!-- Line Chart -->
                        <LineChart :labels="chartLabels" :datasets="chartDatasets" />
                        <!-- Chart Date Range -->
                        <div class="flex justify-center gap-5">
                            <div class="flex items-center gap-1">
                                <span class="h-3.5 w-3.5 rounded-md bg-emerald-400"></span>

                                <p class="text-xs dark:text-gray-300">
                                    {{ report.date_range.previous }}
                                </p>
                            </div>

                            <div class="flex items-center gap-1">
                                <span class="h-3.5 w-3.5 rounded-md bg-sky-400"></span>

                                <p class="text-xs dark:text-gray-300">
                                    {{ report.date_range.current }}
                                </p>
                            </div>
                        </div>

                        <!-- Top Shipping Methods -->
                        <p class="py-2.5 text-base font-semibold text-gray-600 dark:text-white">
                            {{ $t('admin::app.reporting.sales.index.top-shipping-methods') }}
    </p>

                        <!-- Methods -->
                        <template v-if="report.statistics.top_methods.length">
                            <div class="grid gap-7">
                                <div
                                    class="grid"
                                    v-for="method in report.statistics.top_methods"
                                >
                                    <p class="dark:text-white">
                                        {{ method.title }}
                                    </p>

                                    <div class="flex items-center gap-5">
                                        <div class="relative h-2 w-full bg-slate-100">
                                            <div
                                                class="absolute left-0 h-2 bg-emerald-500"
                                                :style="{ 'width': method.progress + '%' }"
                                            ></div>
                                        </div>

                                        <p class="text-sm font-semibold text-gray-600 dark:text-gray-300">
                                            {{ method.formatted_total }}
                                        </p>
                                    </div>
                                </div>
                            </div>
                        </template>

                        <!-- Empty State -->
                        <template v-else>
                            <div class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10">
        <img
            class="h-30 w-30 p-2 dark:mix-blend-exclusion dark:invert"
            :src="$asset('images/empty-placeholders/report-empty.svg')"
        >

        <div class="flex flex-col items-center gap-1.5">

            <p class="text-base font-semibold text-gray-400">
                {{ $t('admin::app.reporting.empty.title') }}
    </p>

            <p class="text-gray-400">
                {{ $t('admin::app.reporting.empty.info') }}
    </p>
        </div>
    </div>
    </template>

                        <!-- Date Range -->
                        <div class="flex justify-end gap-5">
                            <div class="flex items-center gap-1">
                                <span class="h-3.5 w-3.5 rounded-md bg-emerald-400"></span>

                                <p class="text-xs dark:text-gray-300">
                                    {{ report.date_range.current }}
                                </p>
                            </div>
                        </div>
                    </div>
                </div>
            </template>
</template>
