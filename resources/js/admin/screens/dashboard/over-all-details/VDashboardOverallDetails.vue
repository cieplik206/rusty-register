<!-- `v-dashboard-overall-details`, ported from resources/views/admin/dashboard/over-all-details.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VDashboardOverallDetails',
    data() {
        return {
            report: [],

            isLoading: true,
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

            filters.type = 'over-all';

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
                <Shimmer name="dashboard.over-all-details" />
    </template>

            <!-- Total Sales Section -->
            <template v-else>
                <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                    <div class="flex flex-wrap gap-4">
                        <!-- Total Sales -->
                        <div class="flex min-w-50 flex-1 gap-2.5">
                            <div class="h-15 max-h-15 w-full max-w-15 dark:mix-blend-exclusion dark:invert">
                                <img
                                    :src="$asset('images/total-sales.svg')"
                                    :title="$t('admin::app.dashboard.index.total-sales')"
                                >
                            </div>

                            <!-- Sales Stats -->
                            <div class="grid place-content-start gap-1">
                                <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                                    {{ report.statistics.total_sales.formatted_total }}
                                </p>

                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.dashboard.index.total-sales') }}
    </p>

                                <!-- Sales Percentage -->
                                <div class="flex items-center gap-0.5">
                                    <span
                                        class="text-base text-emerald-500"
                                        :class="[report.statistics.total_sales.progress < 0 ? 'icon-down-stat text-red-500 dark:text-red-500!' : 'icon-up-stat text-emerald-500 dark:text-emerald-500!']"
                                    ></span>

                                    <p
                                        class="text-xs font-semibold text-emerald-500"
                                        :class="[report.statistics.total_sales.progress < 0 ?  'text-red-500' : 'text-emerald-500']"
                                    >
                                        {{ Math.abs(report.statistics.total_sales.progress.toFixed(2)) }}%
                                    </p>
                                </div>
                            </div>
                        </div>

                        <!-- Total Orders -->
                        <div class="flex min-w-50 flex-1 gap-2.5">
                            <div class="h-15 max-h-15 w-full max-w-15 dark:mix-blend-exclusion dark:invert">
                                <img
                                    :src="$asset('images/total-orders.svg')"
                                    :title="$t('admin::app.dashboard.index.total-orders')"
                                >
                            </div>

                            <!-- Orders Stats -->
                            <div class="grid place-content-start gap-1">
                                <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                                    {{ report.statistics.total_orders.current }}
                                </p>

                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.dashboard.index.total-orders') }}
    </p>

                                <!-- Order Percentage -->
                                <div class="flex items-center gap-0.5">
                                    <span
                                        class="text-base text-emerald-500"
                                        :class="[report.statistics.total_orders.progress < 0 ? 'icon-down-stat text-red-500 dark:text-red-500!' : 'icon-up-stat text-emerald-500 dark:text-emerald-500!']"
                                    ></span>

                                    <p
                                        class="text-xs font-semibold text-emerald-500"
                                        :class="[report.statistics.total_orders.progress < 0 ?  'text-red-500' : 'text-emerald-500']"
                                    >
                                        {{ Math.abs(report.statistics.total_orders.progress.toFixed(2)) }}%
                                    </p>
                                </div>
                            </div>
                        </div>

                        <!-- Total Customers -->
                        <div class="flex min-w-50 flex-1 gap-2.5">
                            <div class="h-15 max-h-15 w-full max-w-15 dark:mix-blend-exclusion dark:invert">
                                <img
                                    :src="$asset('images/customers.svg')"
                                    :title="$t('admin::app.dashboard.index.total-customers')"
                                >
                            </div>

                            <!-- Customers Stats -->
                            <div class="grid place-content-start gap-1">
                                <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                                    {{ report.statistics.total_customers.current }}
                                </p>

                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.dashboard.index.total-customers') }}
    </p>

                                <!-- Customers Percentage -->
                                <div class="flex items-center gap-0.5">
                                    <span
                                        class="text-base text-emerald-500"
                                        :class="[report.statistics.total_customers.progress < 0 ? 'icon-down-stat text-red-500 dark:text-red-500!' : 'icon-up-stat text-emerald-500 dark:text-emerald-500!']"
                                    ></span>

                                    <p
                                        class="text-xs font-semibold text-emerald-500"
                                        :class="[report.statistics.total_customers.progress < 0 ?  'text-red-500' : 'text-emerald-500']"
                                    >
                                        {{ Math.abs(report.statistics.total_customers.progress.toFixed(2)) }}%
                                    </p>
                                </div>
                            </div>
                        </div>

                        <!-- Average sales -->
                        <div class="flex min-w-50 flex-1 gap-2.5">
                            <div class="h-15 max-h-15 w-full max-w-15 dark:mix-blend-exclusion dark:invert">
                                <img
                                    :src="$asset('images/average-orders.svg')"
                                    :title="$t('admin::app.dashboard.index.average-sale')"
                                >
                            </div>

                            <!-- Sales Stats -->
                            <div class="grid place-content-start gap-1">
                                <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                                    {{ report.statistics.avg_sales.formatted_total }}
                                </p>

                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.dashboard.index.average-sale') }}
    </p>

                                <!-- Sales Percentage -->
                                <div class="flex items-center gap-0.5">
                                    <span
                                        class="text-base text-emerald-500"
                                        :class="[report.statistics.avg_sales.progress < 0 ? 'icon-down-stat text-red-500 dark:text-red-500!' : 'icon-up-stat text-emerald-500 dark:text-emerald-500!']"
                                    ></span>

                                    <p
                                        class="text-xs font-semibold"
                                        :class="[report.statistics.avg_sales.progress < 0 ?  'text-red-500' : 'text-emerald-500']"
                                    >
                                        {{ Math.abs(report.statistics.avg_sales.progress).toFixed(2) }}%
                                    </p>

                                </div>
                            </div>
                        </div>

                        <!-- Unpaid Invoices -->
                        <div class="flex min-w-50 flex-1 gap-2.5">
                            <div class="h-15 max-h-15 w-full max-w-15 dark:mix-blend-exclusion dark:invert">
                                <img
                                    :src="$asset('images/unpaid-invoices.svg')"
                                    :title="$t('admin::app.dashboard.index.total-unpaid-invoices')"
                                >
                            </div>

                            <div class="grid place-content-start gap-1">
                                <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                                    {{ report.statistics.total_unpaid_invoices.formatted_total }}
                                </p>

                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.dashboard.index.total-unpaid-invoices') }}
    </p>
                            </div>
                        </div>
                    </div>
                </div>
            </template>
</template>
