<!-- `v-reporting-customers-with-most-reviews`, ported from resources/views/admin/reporting/customers/most-reviews.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VReportingCustomersWithMostReviews',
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

            filters.type = 'customers-with-most-reviews';

            this.$axios.get(`${$route('admin.reporting.customers.stats')}`, {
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
                <Shimmer name="reporting.customers.most-reviews" />
    </template>

            <!-- Customers with Most Reviews Section -->
            <template v-else>
                <div class="box-shadow relative flex-1 rounded-sm bg-white p-4 dark:bg-gray-900">
                    <!-- Header -->
                    <div class="mb-4 flex items-center justify-between">
                        <p class="text-base font-semibold text-gray-600 dark:text-white">
                            {{ $t('admin::app.reporting.customers.index.customers-with-most-reviews') }}
    </p>

                        <a
                            :href="$route('admin.reporting.customers.view', { 'type': 'customers-with-most-reviews' })"
                            class="cursor-pointer text-sm text-blue-600 transition-all hover:underline"
                        >
                            {{ $t('admin::app.reporting.customers.index.view-details') }}
    </a>
                    </div>

                    <!-- Content -->
                    <div class="grid gap-4">
                        <!-- Customers with Most Reviews -->
                        <template v-if="report.statistics.length">
                            <!-- Customers -->
                            <div class="grid gap-7">
                                <div
                                    class="grid"
                                    v-for="customer in report.statistics"
                                >
                                    <p class="wrap-anywhere dark:text-white">
                                        {{ customer.full_name }}
                                    </p>

                                    <div class="flex items-center gap-5">
                                        <div class="relative h-2 w-full bg-slate-100">
                                            <div
                                                class="absolute left-0 h-2 bg-emerald-500"
                                                :style="{ 'width': customer.progress + '%' }"
                                            ></div>
                                        </div>

                                        <p class="text-sm font-semibold text-gray-600 dark:text-gray-300">
                                            {{ customer.reviews }}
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
