<!-- `v-create-gdpr`, ported from resources/views/admin/customers/gdpr/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateGdpr',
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
        update(params) {
            const formData = new FormData(this.$refs.gdprForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(`${$route('admin.customers.gdpr.update', ':id')}`.replace(':id', params.id), formData)
                .then((response) => {
                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });
                })
                .catch((error) => {
                    this.$emitter.emit('add-flash', { type: 'warning', message: error.response.data.message });
                })
                .finally(() => {
                    this.$refs.gdprUpdateModal.close();

                    this.$refs.datagrid.get();
                });
        },

        editModal(url, id) {
            this.$axios.get(url, { params: { id } })
                .then((response) => {
                    this.$refs.gdprUpdateModal.toggle();

                    this.$refs.modalForm.setValues(response.data.data);
                })
        },
    }
})
</script>

<template>
                <div>
                    <DataTable :src="$route('admin.customers.gdpr.index')" ref="datagrid" :shimmer-columns="7">
                        <template #body="{
                            isLoading,
                            available,
                            applied,
                            selectAll,
                            sort,
                            performAction
                        }">
                            <template v-if="isLoading">
                                <Shimmer name="datagrid.table.body" :columns="7" />
    </template>

                            <template v-else>
                                <div
                                    v-for="record in available.records"
                                    class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                    :style="`grid-template-columns: repeat(${gridsCount}, minmax(0, 1fr))`"
                                >
                                    <!-- ID -->
                                    <p>{{ record.id }}</p>

                                    <!-- Customer Name -->
                                    <p>{{ record.customer_name }}</p>

                                    <!-- Status -->
                                    <p v-html="record.status"></p>

                                    <!-- Type -->
                                    <p>{{ record.type }}</p>

                                    <!-- Message -->
                                    <p>{{ record.message }}</p>

                                    <!-- Created At -->
                                    <p>{{ record.created_at }}</p>

                                    <!-- Actions -->
                                    <div class="flex justify-end">
                                        <template v-if="$can('customers.gdpr_requests.edit')">
    <a @click="editModal(record.actions.find(action => action.index === 'edit')?.url, record.id)">
                                                <span
                                                    :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                    class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                    :title="record.actions.find(action => action.title === `${$t('admin::app.customers.gdpr.index.datagrid.edit')}`)?.title"
                                                >
                                                </span>
                                            </a>
                                        </template>
                                        <template v-if="$can('customers.gdpr_requests.delete')">
    <a @click="performAction(record.actions.find(action => action.index === 'delete'))">
                                                <span
                                                    :class="record.actions.find(action => action.index === 'delete')?.icon"
                                                    class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                    :title="record.actions.find(action => action.title === `${$t('admin::app.customers.gdpr.index.datagrid.delete')}`)?.title"
                                                >
                                                </span>
                                            </a>
                                        </template>
    </div>
                                </div>
                            </template>
                        </template>
                    </DataTable>

                    <!-- Modal Form -->
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                        <form
                            @submit="handleSubmit($event, update)"
                            ref="gdprForm"
                        >
                            <!-- Create Group Modal -->
                            <Dialog ref="gdprUpdateModal"><template #header>
                                    <p class="text-lg font-bold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.customers.gdpr.index.modal.title') }}
    </p>
                                </template><template #content>
                                    <!-- Status -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.customers.gdpr.index.modal.status') }}
    </FormLabel>
                                        <FormControl type="hidden" name="id" />
                                        <FormControl type="select" id="status" name="status" rules="required" :label="$t('admin::app.customers.gdpr.index.modal.status')" :placeholder="$t('admin::app.customers.gdpr.index.modal.status')">
                                            <option value="pending" selected>
                                                {{ $t('admin::app.customers.gdpr.index.modal.pending') }}
    </option>

                                            <option value="processing">
                                                {{ $t('admin::app.customers.gdpr.index.modal.processing') }}
    </option>

                                            <option value="declined">
                                                {{ $t('admin::app.customers.gdpr.index.modal.declined') }}
    </option>

                                            <option value="completed">
                                                {{ $t('admin::app.customers.gdpr.index.modal.completed') }}
    </option>

                                            <option value="revoked">
                                                {{ $t('admin::app.customers.gdpr.index.modal.revoked') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="status" />
    </FormField>
                                    <!-- Type -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.customers.gdpr.index.modal.type') }}
    </FormLabel>
                                        <FormControl type="hidden" name="type" />
                                        <FormControl type="text" id="type" name="type" rules="required" :label="$t('admin::app.customers.gdpr.index.modal.type')" :placeholder="$t('admin::app.customers.gdpr.index.modal.type')" :disabled="true" />
                                        <FormError control-name="type" />
    </FormField>
                                    <!-- Message -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.customers.gdpr.index.modal.message') }}
    </FormLabel>
                                        <FormControl type="textarea" id="message" name="message" rules="required" :label="$t('admin::app.customers.gdpr.index.modal.message')" :placeholder="$t('admin::app.customers.gdpr.index.modal.message')" />
                                        <FormError control-name="message" />
    </FormField>
    </template><template #footer>
                                    <div class="flex items-center gap-x-2.5">
                                        <button
                                            type="submit"
                                            class="primary-button"
                                        >
                                            {{ $t('admin::app.customers.gdpr.index.modal.save-btn') }}
    </button>
                                    </div>
                                </template>
                                <!-- Modal Header -->

                                <!-- Modal Content -->

                                <!-- Modal Footer -->

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
