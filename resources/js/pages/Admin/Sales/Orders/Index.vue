<!-- hand-maintained, ported from resources/views/admin/sales/orders/index.html -->
<script setup lang="ts">
import ListPage from '@admin/components/page/ListPage.vue'
import Button from '@admin/components/ui/Button.vue'
import IncludeCustomersCustomersIndexCreate from '../../../../admin/screens/customers/customers/index/create/Partial.vue'
import VCustomerSearch from '../../../../admin/screens/sales/orders/index/VCustomerSearch.vue'
</script>

<template>
    <ListPage :title="$t('admin::app.sales.orders.index.title')">
        <template #actions>
            <DataTableExport :src="$route('admin.sales.orders.index')" />
            <Button v-if="$can('sales.orders.create')" @click="$refs.selectCustomerComponent.openDrawer()">
                {{ $t('admin::app.sales.orders.index.create-btn') }}
            </Button>
        </template>

        <v-customer-search ref="selectCustomerComponent" />

        <DataTable :src="$route('admin.sales.orders.index')" :isMultiRow="true">
            <template #header="{
                isLoading,
                available,
                applied,
                selectAll,
                sort,
                performAction
            }">
                <template v-if="isLoading">
                    <Shimmer name="datagrid.table.head" :isMultiRow="true" template="repeat(4, minmax(0, 1fr))" :groups="[3, 3, 3, 0]" :imageGroup="3" :massAction="false" />
    </template>

                <template v-else>
                    <!-- Grid Header Columns -->
                    <div class="row datagrid-head datagrid-head-cards grid grid-cols-4">
                        <div
                            class="flex select-none items-center gap-2.5"
                            v-for="(columnGroup, index) in ([['increment_id', 'created_at', 'status'], ['base_grand_total', 'method', 'channel_id'], ['full_name', 'customer_email', 'location'], ['items']] as string[][])"
                        >
                            <p class="text-gray-600 dark:text-gray-300">
                                <span class="[&>*]:after:content-['_/_']">
                                    <template v-for="column in columnGroup">
                                        <span
                                            class="after:content-['/'] last:after:content-['']"
                                            :class="{
                                                'font-medium text-gray-800 dark:text-white': applied.sort.column == column,
                                                'cursor-pointer hover:text-gray-800 dark:hover:text-white': available.columns.find((columnTemp: any) => columnTemp.index === column)?.sortable,
                                            }"
                                            @click="
                                                available.columns.find((columnTemp: any) => columnTemp.index === column)?.sortable ? sort(available.columns.find((columnTemp: any) => columnTemp.index === column)) : {}
                                            "
                                        >
                                            {{ available.columns.find((columnTemp: any) => columnTemp.index === column)?.label }}
                                        </span>
                                    </template>
                                </span>

                                <i
                                    class="align-text-bottom text-base text-gray-800 dark:text-white ltr:ml-1.5 rtl:mr-1.5"
                                    :class="[applied.sort.order === 'asc' ? 'icon-down-stat': 'icon-up-stat']"
                                    v-if="columnGroup.includes(applied.sort.column)"
                                >
                                </i>
                            </p>
                        </div>
                    </div>
                </template>
            </template>

            <template #body="{
                isLoading,
                available,
                applied,
                selectAll,
                sort,
                performAction
            }">
                <template v-if="isLoading">
                    <Shimmer name="datagrid.table.body" :isMultiRow="true" template="repeat(4, minmax(0, 1fr))" :groups="[3, 3, 3, 0]" :imageGroup="3" :massAction="false" />
    </template>

                <template v-else>
                    <!-- Order Rows -->
                    <div
                        class="row grid grid-cols-1 sm:grid-cols-2 md:grid-cols-4 gap-y-4 border-b px-2 sm:px-4 py-2.5 transition-all hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950"
                        v-for="record in available.records"
                    >
                        <!-- Order Id, Created, Status Section -->
                        <div class="flex flex-col gap-1.5">
                            <p class="text-sm sm:text-base font-semibold text-gray-800 dark:text-white">
                                {{ ($t('admin::app.sales.orders.index.datagrid.id')).replace(':id', record.increment_id) }}
                            </p>

                            <p class="text-xs sm:text-sm text-gray-600 dark:text-gray-300">
                                {{ record.created_at }}
                            </p>

                            <p v-html="record.status"></p>
                        </div>

                        <!-- Total Amount, Pay Via, Channel -->
                        <div class="flex flex-col gap-1.5">
                            <p class="text-sm sm:text-base font-semibold text-gray-800 dark:text-white">
                                {{ $admin.formatPrice(record.base_grand_total) }}
                            </p>

                            <p class="text-xs sm:text-sm text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.index.datagrid.pay-by', { 'method': '' }) }}{{ record.method }}
                            </p>

                            <p class="text-xs sm:text-sm text-gray-600 dark:text-gray-300">
                                {{ record.channel_name }}
                            </p>
                        </div>

                        <!-- Customer, Email, Location Section -->
                        <div class="flex flex-col gap-1.5">
                            <p class="text-sm sm:text-base text-gray-800 dark:text-white">
                                {{ record.full_name }}
                            </p>

                            <p class="text-xs sm:text-sm text-gray-600 dark:text-gray-300">
                                {{ record.customer_email }}
                            </p>

                            <p class="text-xs sm:text-sm text-gray-600 dark:text-gray-300">
                                {{ record.location }}
                            </p>
                        </div>

                        <!-- Images Section -->
                        <div class="flex items-center justify-between gap-x-2">
                            <div
                                class="flex flex-col gap-1.5 text-xs sm:text-sm"
                                v-html="record.items"
                            >
                            </div>

                            <a :href="`${$route('admin.sales.orders.view', ':id')}`.replace(':id', record.id)">
                                <span class="icon-sort-right rtl:icon-sort-left cursor-pointer p-1.5 text-xl sm:text-2xl hover:rounded-md hover:bg-gray-200 dark:hover:bg-gray-800 ltr:ml-1 rtl:mr-1"></span>
                            </a>
                        </div>
                    </div>
                </template>
            </template>
        </DataTable>
        <IncludeCustomersCustomersIndexCreate />
    </ListPage>
</template>
