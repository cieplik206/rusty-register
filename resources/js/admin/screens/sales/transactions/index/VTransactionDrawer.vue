<!-- `v-transaction-drawer`, ported from resources/views/admin/sales/transactions/index.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VTransactionDrawer',
    data() {
        return {
            data: {},
        }
    },

    computed: {
        gridsCount() {
            let count = this.$refs.datagrid.available.columns.length;

            if (this.$refs.datagrid.available.actions.length) {
                ++count;
            }

            if (this.$refs.datagrid.available.massActions.length) {
                ++count;
            }

            return count;
        },
    },

    methods: {
        view(url) {
            this.$axios.get(url)
                .then((response) => {
                    this.$refs.transaction.open(),

                    this.data = response.data.data
                })
                .catch(error => {
                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });

        },
    }
})
</script>

<template>
                <DataTable :src="$route('admin.sales.transactions.index')" :isMultiRow="true" ref="datagrid" :shimmer-columns="8" :shimmer-multi-row="false">
                    <template #body="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.body" :columns="8" />
    </template>

                        <template v-else>
                            <div
                                v-for="record in available.records"
                                class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                :style="`grid-template-columns: repeat(${gridsCount}, minmax(0, 1fr))`"
                            >
                                <!-- ID -->
                                <p
                                    class="wrap-break-word"
                                    v-text="record.id"
                                >
                                </p>

                                <!-- Transaction ID -->
                                <p
                                    class="wrap-break-word"
                                    v-text="record.transaction_id"
                                >
                                </p>

                                <!-- Amount -->
                                <p class="wrap-break-word">
                                    {{ $admin.formatPrice(record.amount) }}
                                </p>

                                <!-- Invoice ID -->
                                <p
                                    class="wrap-break-word"
                                    v-html="record.invoice_id"
                                >
                                </p>

                                <!-- Order ID -->
                                <p
                                    class="wrap-break-word"
                                    v-html="record.order_id"
                                >
                                </p>

                                <!-- Status -->
                                <p
                                    class="wrap-break-word"
                                    v-html="record.status"
                                >
                                </p>

                                <!-- Date -->
                                <p
                                    class="wrap-break-word"
                                    v-text="record.created_at"
                                >
                                </p>

                                <!-- Actions -->
                                <template v-if="$can('sales.transactions.view')">
    <div class="flex justify-end">
                                        <a
                                            v-if="record.actions.find(action => action.title === `${$t('admin::app.sales.transactions.index.datagrid.view')}`)"
                                            @click="view(record.actions.find(action => action.title === `${$t('admin::app.sales.transactions.index.datagrid.view')}`)?.url)"
                                        >
                                            <span
                                                class="icon-sort-right rtl:icon-sort-left cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 ltr:ml-1 rtl:mr-1"
                                                role="button"
                                                tabindex="0"
                                            >
                                            </span>
                                        </a>
                                    </div>
                                </template>
    </div>
                        </template>
                    </template>
                </DataTable>
                <!-- Drawer content -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">
                    <Drawer ref="transaction"><template #header>
                            <div class="grid gap-y-2.5 py-3 dark:border-gray-800 max-sm:px-4">
                                <p class="text-xl font-medium dark:text-white">
                                    {{ $t('admin::app.sales.transactions.index.view.title') }}
    </p>
                            </div>
                        </template><template #content>
                            <div class="flex flex-col gap-4">
                                <div class="flex w-full justify-between p-2">
                                    <div class="flex flex-col gap-y-1.5">
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.transactions.index.view.transaction-id') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.transactions.index.view.order-id') }}
    </p>

                                        <p
                                            v-if="data.invoice_id"
                                            class="text-gray-600 dark:text-gray-300"
                                        >
                                            {{ $t('admin::app.sales.transactions.index.view.invoice-id') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.transactions.index.view.payment-method') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.transactions.index.view.status') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.transactions.index.view.created-at') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.transactions.index.view.amount') }}
    </p>
                                    </div>

                                    <div class="flex flex-col gap-y-1.5">
                                        <p
                                            class="text-gray-600 dark:text-gray-300"
                                            v-text="data.transaction_id"
                                        >
                                        </p>

                                        <p
                                            class="text-gray-600 dark:text-gray-300"
                                            v-text="data.order_id"
                                        >
                                        </p>

                                        <p
                                            v-if="data.invoice_id"
                                            class="text-gray-600 dark:text-gray-300"
                                            v-text="data.invoice_id"
                                        >
                                        </p>

                                        <p
                                            class="text-gray-600 dark:text-gray-300"
                                            v-text="data.payment_title"
                                        >
                                        </p>

                                        <p
                                            class="text-gray-600 dark:text-gray-300"
                                            v-html="data.status"
                                        >
                                        </p>

                                        <p
                                            class="text-gray-600 dark:text-gray-300"
                                            v-text="data.created_at ?? 'N/A'"
                                        >
                                        </p>

                                        <p
                                            class="text-gray-600 dark:text-gray-300"
                                            v-text="data.amount"
                                        >
                                        </p>
                                    </div>
                                </div>
                            </div>
                        </template>
                        <!-- Drawer Header -->

                        <!-- Drawer Content -->

                    </Drawer>
    </div>
</template>
