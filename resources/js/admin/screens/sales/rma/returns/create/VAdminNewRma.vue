<!-- `v-admin-new-rma`, ported from resources/views/admin/sales/rma/returns/create.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'
import VOrderItemsList from './VOrderItemsList.vue'

export default defineComponent({
    name: 'VAdminNewRma',
    components: { VOrderItemsList },

    data() {
        return {
            isSelect: 0,
            refreshComponent: 1,
            rmaFormButton: false,
            rmaFormSubmit: true,
        }
    },

    mounted() {
        this.$emitter.on('valid-rma', (data) => {
            if (data.isValid) {
                this.rmaFormButton = true;
            }
        })
    },

    methods: {
        productAvail(record) {
            this.isSelect = record.id;

            ++this.refreshComponent;

            this.$refs.rmaModel.toggle();
        },

        async rmaSubmit(params, { resetForm, setErrors }) {
            let formData = new FormData(this.$refs.rmaSubmit);

            this.rmaFormSubmit = false;

            try {
                const response = await this.$axios.post(`${$route('admin.sales.rma.requests.store')}`, formData);

                window.location.href = response.data.redirect_url;
            } catch (error) {
                this.rmaFormSubmit = true;

                if (error.response && error.response.data && error.response.data.errors) {
                    this.$emitter.emit('add-flash', { type: 'error', message: error.response.data.message });
                }
            }
        },
    }
})
</script>

<template>
                <div class="w-full overflow-auto">
                    <DataTable :src="$route('admin.sales.rma.requests.create')">
                        <template #header="{
                            isLoading,
                            available,
                            applied,
                            selectAll,
                            sort,
                            performAction
                        }">
                            <template v-if="! isLoading">
                                <div class="row datagrid-head datagrid-head-cards grid grid-cols-[0.5fr_1fr_1fr_0.7fr_1fr_1fr_0.3fr] grid-rows-1">
                                    <div
                                        class="flex gap-2.5 items-center select-none"
                                        v-for="(columnGroup, index) in [['increment_id'], ['customer_name'], ['status'], ['base_grand_total'], ['method_title'], ['created_at']]"
                                    >
                                        <p class="text-gray-600 dark:text-gray-300">
                                            <span class="[&>*]:after:content-['_/_']">
                                                <template v-for="column in columnGroup">
                                                    <span
                                                        class="after:content-['/'] last:after:content-['']"
                                                        :class="{
                                                            'text-gray-800 dark:text-white font-medium': applied.sort.column == column,
                                                            'cursor-pointer hover:text-gray-800 dark:hover:text-white': available.columns.find(columnTemp => columnTemp.index === column)?.sortable,
                                                        }"
                                                        @click="
                                                        available.columns.find(columnTemp => columnTemp.index === column)?.sortable ? sort(available.columns.find(columnTemp => columnTemp.index === column)): {}
                                                        "
                                                    >
                                                        {{ available.columns.find(columnTemp => columnTemp.index === column)?.label }}
                                                    </span>
                                                </template>
                                            </span>

                                            <i
                                                class="ltr:ml-1.5 rtl:mr-1.5 text-base text-gray-800 dark:text-white align-text-bottom"
                                                :class="[applied.sort.order === 'asc' ? 'icon-down-stat': 'icon-up-stat']"
                                                v-if="columnGroup.includes(applied.sort.column)"
                                            ></i>
                                        </p>
                                    </div>

                                    <p class="flex justify-end text-gray-600 cursor-pointer">
                                        {{ $t('admin::app.settings.data-transfer.imports.edit.action') }}
    </p>
                                </div>
                            </template>

                            <!-- Datagrid Head Shimmer -->
                            <template v-else>
                                <Shimmer name="datagrid.table.head" :isMultiRow="true" template="0.5fr 1fr 1fr 0.7fr 1fr 1fr 0.3fr" :groups="[1, 1, 1, 1, 1, 1, 1]" :massAction="false" />
    </template>
                        </template>

                        <!-- Datagrid Body -->
                        <template #body="{
                            isLoading,
                            available,
                            applied,
                            selectAll,
                            sort,
                            performAction
                        }">
                            <template v-if="! isLoading">
                                <div
                                    class="row datagrid-card grid grid-cols-[0.5fr_1fr_1fr_0.7fr_1fr_1fr_0.3fr] grid-rows-1 items-center gap-2.5 px-4 py-2.5 border-b dark:border-gray-800 transition-all hover:bg-gray-50 dark:hover:bg-gray-950"
                                    v-for="record in available.records"
                                >
                                    <p
                                        class="text-gray-600 dark:text-gray-300"
                                        :data-label="available.columns.find(column => column.index === 'increment_id')?.label"
                                        v-html="record.increment_id"
                                    >
                                    </p>

                                    <p
                                        class="text-gray-600 dark:text-gray-300"
                                        :data-label="available.columns.find(column => column.index === 'customer_name')?.label"
                                    >
                                        {{ record.customer_name }}
                                    </p>

                                    <p
                                        :data-label="available.columns.find(column => column.index === 'status')?.label"
                                        v-html="record.status"
                                    >
                                    </p>

                                    <p
                                        class="text-gray-600 dark:text-gray-300"
                                        :data-label="available.columns.find(column => column.index === 'base_grand_total')?.label"
                                        v-html="record.base_grand_total"
                                    >
                                    </p>

                                    <p
                                        class="text-gray-600 dark:text-gray-300"
                                        :data-label="available.columns.find(column => column.index === 'method_title')?.label"
                                        v-html="record.method_title"
                                    >
                                    </p>

                                    <p
                                        class="text-gray-600 dark:text-gray-300"
                                        :data-label="available.columns.find(column => column.index === 'created_at')?.label"
                                        v-html="record.created_at"
                                    >
                                    </p>

                                    <div
                                        class="flex items-center justify-end"
                                        data-label="actions"
                                    >
                                        <a
                                            class="icon-edit cursor-pointer text-2xl"
                                            @click="productAvail(record)"
                                        >
                                        </a>
                                    </div>
                                </div>
                            </template>

                            <!-- Datagrid Body Shimmer -->
                            <template v-else>
                                <Shimmer name="datagrid.table.body" :isMultiRow="true" template="0.5fr 1fr 1fr 0.7fr 1fr 1fr 0.3fr" :groups="[1, 1, 1, 1, 1, 1, 1]" :massAction="false" />
    </template>
                        </template>
                    </DataTable>
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                        <form
                            @submit="handleSubmit($event, rmaSubmit)"
                            enctype="multipart/form-data"
                            ref="rmaSubmit"
                        >
                            <Dialog ref="rmaModel" panel-class="max-w-192" :slot-attrs="{ 'content': { 'class': 'bg-gray-50 dark:bg-gray-950' } }"><template #header>
                                    <h2 class="text-base font-medium max-md:text-base dark:text-gray-300">
                                        {{ $t('admin::app.sales.rma.create-rma.create-title') }}
    </h2>
                                </template><template #content>
                                    <div
                                        class="journal-scroll flex flex-col gap-3 overflow-auto ltr:pr-1.5 rtl:pl-1.5 dark:text-gray-300"
                                        style="min-height: 420px; max-height: 60vh;"
                                    >
                                        <v-order-items-list :key="refreshComponent" :order-id="isSelect" />
                                    </div>
                                </template><template #footer>
                                    <div class="flex justify-end">
                                        <button
                                            type="submit"
                                            :disabled="!rmaFormButton || !rmaFormSubmit"
                                            class="primary-button"
                                        >
                                            <svg v-if="!rmaFormSubmit" aria-hidden="true" class="w-5 h-5 text-gray-200 animate-spin fill-blue-600" viewBox="0 0 100 101" fill="none" xmlns="http://www.w3.org/2000/svg">
                                                <path d="M100 50.5908C100 78.2051 77.6142 100.591 50 100.591C22.3858 100.591 0 78.2051 0 50.5908C0 22.9766 22.3858 0.59082 50 0.59082C77.6142 0.59082 100 22.9766 100 50.5908ZM9.08144 50.5908C9.08144 73.1895 27.4013 91.5094 50 91.5094C72.5987 91.5094 90.9186 73.1895 90.9186 50.5908C90.9186 27.9921 72.5987 9.67226 50 9.67226C27.4013 9.67226 9.08144 27.9921 9.08144 50.5908Z" fill="currentColor"/>
                                                <path d="M93.9676 39.0409C96.393 38.4038 97.8624 35.9116 97.0079 33.5539C95.2932 28.8227 92.871 24.3692 89.8167 20.348C85.8452 15.1192 80.8826 10.7238 75.2124 7.41289C69.5422 4.10194 63.2754 1.94025 56.7698 1.05124C51.7666 0.367541 46.6976 0.446843 41.7345 1.27873C39.2613 1.69328 37.813 4.19778 38.4501 6.62326C39.0873 9.04874 41.5694 10.4717 44.0505 10.1071C47.8511 9.54855 51.7191 9.52689 55.5402 10.0491C60.8642 10.7766 65.9928 12.5457 70.6331 15.2552C75.2735 17.9648 79.3347 21.5619 82.5849 25.841C84.9175 28.9121 86.7997 32.2913 88.1811 35.8758C89.083 38.2158 91.5421 39.6781 93.9676 39.0409Z" fill="currentFill"/>
                                            </svg>

                                            {{ $t('admin::app.sales.rma.create-rma.save-btn') }}
    </button>
                                    </div>
                                </template>
                                <!-- Modal Header -->

                                <!-- Modal Content -->

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
