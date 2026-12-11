<!-- `v-create-group`, ported from resources/views/admin/customers/groups/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateGroup',
    data() {
        return {
            selectedGroups: 0,

            isLoading: false,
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
        updateOrCreate(params, { resetForm, setErrors  }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.groupCreateForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.customers.groups.update')}` : `${$route('admin.customers.groups.store')}`, formData)
                .then((response) => {
                    this.isLoading = false;

                    this.$refs.groupUpdateOrCreateModal.close();

                    this.$refs.datagrid.get();

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    resetForm();
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        editModal(value) {
            this.$refs.groupUpdateOrCreateModal.toggle();

            this.$refs.modalForm.setValues(value);
        },
    }
})
</script>

<template>
                <div>
                    <div class="flex items-center justify-between">
                        <p class="text-xl font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.customers.groups.index.title') }}
    </p>

                        <div class="flex items-center gap-x-2.5">
                            <div class="flex items-center gap-x-2.5">
                                <!-- Create a new Group -->
                                <template v-if="$can('customers.groups.create')">
    <button
                                        type="button"
                                        class="primary-button"
                                        @click="selectedGroups=0; $refs.groupUpdateOrCreateModal.open()"
                                    >
                                        {{ $t('admin::app.customers.groups.index.create.create-btn') }}
    </button>
                                </template>
    </div>
                        </div>
                    </div>

                    <DataTable :src="$route('admin.customers.groups.index')" ref="datagrid" :shimmer-columns="4">
                        <template #body="{
                            isLoading,
                            available,
                            applied,
                            selectAll,
                            sort,
                            performAction
                        }">
                            <template v-if="isLoading">
                                <Shimmer name="datagrid.table.body" :columns="4" />
    </template>

                            <template v-else>
                                <div
                                    v-for="record in available.records"
                                    class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                    :style="`grid-template-columns: repeat(${gridsCount}, minmax(0, 1fr))`"
                                >
                                    <!-- ID -->
                                    <p>{{ record.id }}</p>

                                    <!-- Code -->
                                    <p>{{ record.code }}</p>

                                    <!-- Name -->
                                    <p>{{ record.name }}</p>

                                    <!-- Actions -->
                                    <div class="flex justify-end">
                                        <template v-if="$can('customers.groups.edit')">
    <a @click="selectedGroups=1; editModal(record)">
                                                <span
                                                    :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                    class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                    :title="record.actions.find(action => action.title === `${$t('admin::app.customers.groups.index.datagrid.edit')}`)?.title"
                                                >
                                                </span>
                                            </a>
                                        </template>
                                        <template v-if="$can('customers.groups.delete')">
    <a @click="performAction(record.actions.find(action => action.index === 'delete'))">
                                                <span
                                                    :class="record.actions.find(action => action.index === 'delete')?.icon"
                                                    class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                    :title="record.actions.find(action => action.title === `${$t('admin::app.customers.groups.index.datagrid.delete')}`)?.title"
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
                            @submit="handleSubmit($event, updateOrCreate)"
                            ref="groupCreateForm"
                        >
                            <!-- Create Group Modal -->
                            <Dialog ref="groupUpdateOrCreateModal"><template #header>
                                    <p class="text-lg font-bold text-gray-800 dark:text-white">
                                        <span v-if="selectedGroups">
                                            {{ $t('admin::app.customers.groups.index.edit.title') }}
    </span>

                                        <span v-else>
                                            {{ $t('admin::app.customers.groups.index.create.title') }}
    </span>
                                    </p>
                                </template><template #content>
                                    <!-- Code -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.customers.groups.index.create.code') }}
    </FormLabel>
                                        <FormControl type="hidden" name="id" />
                                        <FormControl type="text" id="code" name="code" rules="required" :label="$t('admin::app.customers.groups.index.create.code')" :placeholder="$t('admin::app.customers.groups.index.create.code')" />
                                        <FormError control-name="code" />
    </FormField>
                                    <!-- Last Name -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.customers.groups.index.create.name') }}
    </FormLabel>
                                        <FormControl type="text" id="last_name" name="name" rules="required" :label="$t('admin::app.customers.groups.index.create.name')" :placeholder="$t('admin::app.customers.groups.index.create.name')" />
                                        <FormError control-name="name" />
    </FormField>
    </template><template #footer>
                                    <!-- Save Button -->
                                    <Button button-type="submit" class="primary-button" :title="$t('admin::app.customers.groups.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                                <!-- Modal Header -->

                                <!-- Modal Content -->

                                <!-- Modal Footer -->

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
