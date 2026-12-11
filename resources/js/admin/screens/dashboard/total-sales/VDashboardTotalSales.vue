<!-- `v-dashboard-total-sales`, ported from resources/views/admin/dashboard/total-sales.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VDashboardTotalSales',
    data() {
        return {
            report: [],

            isLoading: true,
        }
    },

    computed: {
        chartLabels() {
            return this.report.statistics.over_time.map(({ label }) => label);
        },

        chartDatasets() {
            return [{
                data: this.report.statistics.over_time.map(({ total }) => total),
                barThickness: 6,
                backgroundColor: '#598de6',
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

            filters.type = 'total-sales';

            this.$axios.get(`${$route('admin.dashboard.stats')}`, {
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
                <Shimmer name="dashboard.total-sales" />
    </template>

            <!-- Total Sales Section -->
            <template v-else>
                <div class="grid gap-4 border-b px-4 py-2 dark:border-gray-800">
                    <div class="flex justify-between gap-2">
                        <div class="flex flex-col justify-between gap-1">
                            <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.dashboard.index.total-sales') }}
    </p>

                            <!-- Total Order Revenue -->
                            <p class="text-lg font-bold leading-none text-gray-800 dark:text-white">
                                {{ report.statistics.total_sales.formatted_total }}
                            </p>
                        </div>

                        <div class="flex flex-col justify-between gap-1">
                            <!-- Orders Time Duration -->
                            <p class="text-right text-xs font-semibold text-gray-400 dark:text-white">
                                {{ report.date_range }}
                            </p>

                            <!-- Total Orders -->
                            <p class="text-right text-xs font-semibold text-gray-400 dark:text-white">
                                {{ ($t('admin::app.dashboard.index.order')).replace(':total_orders', report.statistics.total_orders.current ?? 0) }}
                            </p>
                        </div>
                    </div>

                    <!-- Bar Chart -->
                    <BarChart :labels="chartLabels" :datasets="chartDatasets" :aspect-ratio="1.41" />
    </div>
            </template>
</template>
