<!-- `v-reporting-stats-table`, ported from resources/views/admin/reporting/view.html -->
<script>
import { defineComponent } from 'vue'
import { $cat, $core, $props, $requestQuery, $route, $t } from '@admin/runtime'

export default defineComponent({
    name: 'VReportingStatsTable',
    data() {
        return {
            channels: [
                {
                    name: `${$t('admin::app.reporting.view.all-channels')}`,
                    code: ''
                },
                ...($core.getAllChannels()),
            ],

            filters: {
                type: `${$requestQuery('type')}`,

                period: 'day',

                channel: '',

                start: `${$props().startDate}`,

                end: `${$props().endDate}`,
            },

            reporting: [],

            isLoading: true,

            entity: `${$props().entity}`,

            sortColumn: null,

            sortDirection: 'asc',
        }
    },

    mounted() {
        this.getStats();
    },

    computed: {
        /**
         * The report's rows in the order the operator asked for, comparing numerically
         * where both values read as numbers and alphabetically otherwise.
         *
         * @returns {array}
         */
        sortedRecords() {
            const records = this.reporting?.statistics?.records ?? [];

            if (! this.sortColumn) {
                return records;
            }

            const direction = this.sortDirection === 'asc' ? 1 : -1;

            return [...records].sort((a, b) => {
                const aVal = a[this.sortColumn];
                const bVal = b[this.sortColumn];

                if (aVal === null || aVal === undefined) return 1;
                if (bVal === null || bVal === undefined) return -1;

                const aNum = typeof aVal === 'number' ? aVal : parseFloat(String(aVal).replace(/[^0-9.\-]/g, ''));
                const bNum = typeof bVal === 'number' ? bVal : parseFloat(String(bVal).replace(/[^0-9.\-]/g, ''));

                const bothNumeric = ! isNaN(aNum) && ! isNaN(bNum)
                    && /^[\s\-+]*[\d.,\s$€£¥₹%]+$/.test(String(aVal))
                    && /^[\s\-+]*[\d.,\s$€£¥₹%]+$/.test(String(bVal));

                if (bothNumeric) {
                    return (aNum - bNum) * direction;
                }

                return String(aVal).localeCompare(String(bVal)) * direction;
            });
        }
    },

    watch: {
        filters: {
            handler() {
                this.getStats();
            },

            deep: true
        }
    },

    methods: {
        /**
         * Take a chosen range in one assignment, so the table is asked to reload once
         * rather than once per end of the range.
         *
         * @param {object} range
         * @param {string} range.start
         * @param {string} range.end
         * @returns {void}
         */
        applyDateRange({ start, end }) {
            this.filters = { ...this.filters, start, end };
        },

        /**
         * Fetch the report for the filters as they currently stand.
         *
         * @returns {void}
         */
        getStats() {
            this.isLoading = true;

            this.$axios.get(`${$route($cat('admin.reporting.', $props().entity, '.view.stats'))}`, {
                    params: this.filters
                })
                .then(response => {
                    this.reporting = response.data;

                    this.isLoading = false;
                })
                .catch(error => {});
        },

        /**
         * Sort on a column, turning the direction around when it is already the one
         * being sorted on.
         *
         * @param {string} column
         * @returns {void}
         */
        toggleSort(column) {
            if (this.sortColumn === column) {
                this.sortDirection = this.sortDirection === 'asc' ? 'desc' : 'asc';
            } else {
                this.sortColumn = column;
                this.sortDirection = 'asc';
            }
        },

        /**
         * Open the report as a file in the requested format, carrying the same filters
         * the table is showing.
         *
         * @param {string} format
         * @returns {void}
         */
        exportReporting(format) {
            let filters = this.filters;

            filters.format = format;

            window.open(
                `${$route($cat('admin.reporting.', $props().entity, '.export'))}?`  + new URLSearchParams(filters).toString(),
                '_blank'
            );
        }
    }
})
</script>

<template>
                <div>
                    <!-- Page Header -->
                    <div class="mb-5 flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <!-- Title -->
                        <div class="grid gap-1.5">
                            <p class="text-xl font-bold leading-6 text-gray-800 dark:text-white">
                                {{ $t($cat('admin::app.reporting.', $page.props.entity, '.index.', $requestQuery('type'))) }}
    </p>
                        </div>

                        <!-- Actions -->
                        <div class="flex items-center gap-1.5">
                           <!-- Back Button -->
                            <div>
                                <a v-if="entity === 'customers'"
                                    :href="$route('admin.reporting.customers.index')"
                                    class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800">
                                    {{ $t('admin::app.reporting.view.back-btn') }}
    </a>

                                <a v-else-if="entity === 'products'"
                                    :href="$route('admin.reporting.products.index')"
                                    class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800">
                                    {{ $t('admin::app.reporting.view.back-btn') }}
    </a>

                                <a v-else
                                    :href="$route('admin.reporting.sales.index')"
                                    class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800">
                                    {{ $t('admin::app.reporting.view.back-btn') }}
    </a>
                            </div>

                            <!-- Export Button -->
                            <Dropdown position="bottom-right" :slot-attrs="{ 'menu': { 'class': 'p-0! shadow-[0_5px_20px_rgba(0,0,0,0.15)] dark:border-gray-800' } }"><template #toggle>
                                    <div class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800">
                                        <span class="icon-admin-export text-xl text-gray-600"></span>

                                        {{ $t('admin::app.export.export') }}
    </div>
                                </template><template #menu>
                                    <DropdownItem>
                                        <span @click="exportReporting('csv')">
                                            {{ $t('admin::app.reporting.view.export-csv') }}
    </span>
                                    </DropdownItem>
                                    <DropdownItem>
                                        <span @click="exportReporting('xls')">
                                            {{ $t('admin::app.reporting.view.export-xls') }}
    </span>
                                    </DropdownItem>
    </template>

                            </Dropdown>
    </div>
                    </div>

                    <div class="mb-5 flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <div class="flex items-center gap-x-1">
                            <!-- Channel Filter -->
                            <template v-if="channels.length > 2">
                                <Dropdown :position="$cat('bottom-', ($core.getCurrentLocale()?.direction == 'ltr' ? 'left' : 'right'))" :slot-attrs="{ 'menu': { 'class': 'p-0! shadow-[0_5px_20px_rgba(0,0,0,0.15)] dark:border-gray-800' } }"><template #toggle>
                                        <button
                                            type="button"
                                            class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                                        >
                                            <span class="icon-store text-2xl"></span>

                                            {{ channels.find(channel => channel.code == filters.channel).name }}

                                            <span class="icon-sort-down text-2xl"></span>
                                        </button>
                                    </template><template #menu>
                                        <DropdownItem v-for="channel in channels" :class="{'bg-gray-100 dark:bg-gray-950': channel.code == filters.channel}" @click="filters.channel = channel.code">
                                            {{ channel.name }}
                                        </DropdownItem>
    </template>

                                </Dropdown>
    </template>

                            <!-- Day Filter -->
                            <template v-if="$in($requestQuery('type'), ['total-sales', 'total-orders', 'average-sales', 'tax-collected', 'shipping-collected', 'refunds', 'total-customers', 'total-sold-quantities', 'total-products-added-to-wishlist'])">
    <div class="relative inline-flex w-full max-w-max">
                                    <select
                                        class="w-full cursor-pointer appearance-none rounded-md border bg-white px-2.5 py-1.5 pr-8 text-center leading-6 text-gray-600 transition hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                        v-model="filters.period"
                                    >
                                        <option value="day">
                                            {{ $t('admin::app.reporting.view.day') }}
    </option>

                                        <option value="month">
                                            {{ $t('admin::app.reporting.view.month') }}
    </option>

                                        <option value="year">
                                            {{ $t('admin::app.reporting.view.year') }}
    </option>
                                    </select>

                                    <span class="icon-sort-down pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 transform text-2xl text-gray-600 dark:text-gray-300"></span>
                                </div>
                            </template>
    </div>

                        <!-- Actions -->
                        <div class="flex items-center gap-1.5">
                            <DateRangePicker :start-label="$t('admin::app.reporting.view.start-date')" :end-label="$t('admin::app.reporting.view.end-date')" :start="filters.start" :end="filters.end" @change="applyDateRange" />
    </div>
                    </div>

                    <div class="table-responsive box-shadow grid w-full overflow-hidden rounded-sm bg-white wrap-anywhere dark:bg-gray-900">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.head" :columns="3" :actions="false" />
                            <Shimmer name="datagrid.table.body" :columns="3" :rows="10" :actions="false" />
    </template>

                        <template v-else>
                            <!-- Table Header -->
                            <div
                                class="row grid grid-cols-4 grid-rows-1 items-center gap-2.5 border-b bg-gray-50 px-4 py-2.5 font-semibold text-gray-600 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                :style="`grid-template-columns: repeat(${reporting.statistics.columns.length}, minmax(0, 1fr))`"
                            >
                                <div
                                    class="flex cursor-pointer select-none items-center gap-2.5"
                                    v-for="column in reporting.statistics.columns"
                                    @click="toggleSort(column.key)"
                                >
                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ column.label }}
                                    </p>

                                    <span
                                        class="text-base leading-none"
                                        :class="{
                                            'icon-sort-up text-blue-600 dark:text-blue-400': sortColumn === column.key && sortDirection === 'asc',
                                            'icon-sort-down text-blue-600 dark:text-blue-400': sortColumn === column.key && sortDirection === 'desc',
                                            'icon-sort-up-down text-gray-400': sortColumn !== column.key,
                                        }"
                                    ></span>
                                </div>
                            </div>

                            <!-- Table Body -->
                            <div
                                class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950" style="grid-template-columns: repeat(4, minmax(0, 1fr));"
                                :style="`grid-template-columns: repeat(${reporting.statistics.columns.length}, minmax(0, 1fr))`"
                                v-if="sortedRecords.length"
                                v-for="record in sortedRecords"
                            >
                                <p v-for="column in reporting.statistics.columns">
                                    <a
                                        v-if="column.link && record[column.link]"
                                        :href="record[column.link]"
                                        class="text-blue-600 transition-all hover:underline dark:text-blue-400"
                                    >
                                        {{ record[column.key] }}
                                    </a>

                                    <template v-else>
                                        {{ record[column.key] }}
                                    </template>
                                </p>
                            </div>

                            <div
                                v-else
                                class="row grid gap-2.5 border-b px-4 py-4 text-center text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                            >
                                <p>{{ $t('admin::app.reporting.view.not-available') }}</p>
                            </div>
                        </template>
                    </div>
                </div>
</template>
