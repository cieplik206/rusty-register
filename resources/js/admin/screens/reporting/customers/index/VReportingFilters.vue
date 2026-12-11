<!-- `v-reporting-filters`, ported from resources/views/admin/reporting/customers/index.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $props, $t } from '@admin/runtime'

export default defineComponent({
    name: 'VReportingFilters',
    data() {
        return {
            channels: [
                {
                    name: `${$t('admin::app.reporting.customers.index.all-channels')}`,
                    code: ''
                },
                ...($core.getAllChannels()),
            ],

            filters: {
                channel: '',

                start: `${$props().startDate}`,

                end: `${$props().endDate}`,
            }
        }
    },

    watch: {
        filters: {
            handler() {
                this.$emitter.emit('reporting-filter-updated', this.filters);
            },

            deep: true
        }
    },

    methods: {
        /**
         * Take a chosen range in one assignment, so the widgets are asked to reload once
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
    },
})
</script>

<template>
                <div class="flex gap-1.5">
                    <template v-if="channels.length > 2">
                        <Dropdown position="bottom-right" :slot-attrs="{ 'menu': { 'class': 'p-0! shadow-[0_5px_20px_rgba(0,0,0,0.15)] dark:border-gray-800' } }"><template #toggle>
                                <button
                                    type="button"
                                    class="inline-flex w-full cursor-pointer appearance-none items-center justify-between gap-x-2 rounded-md border bg-white px-2.5 py-1.5 text-center text-sm leading-6 text-gray-600 transition-all marker:shadow-sm hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                >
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

                    <DateRangePicker :start-label="$t('admin::app.reporting.customers.index.start-date')" :end-label="$t('admin::app.reporting.customers.index.end-date')" :start="filters.start" :end="filters.end" @change="applyDateRange" />
    </div>
</template>
