<!-- `v-rma-rules`, ported from resources/views/admin/sales/rma/rules/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VRmaRules',
    data() {
        return {
            rules: {},

            selectedLocales: 0,
        }
    },

    methods: {
        updateOrCreate(params, {
            resetForm,
            setErrors
        }) {
            let formData = new FormData(this.$refs.createRulesForm);

            let url;

            url = `${$route('admin.sales.rma.rules.store')}`;

            if (params.id) {
                url = `${$route('admin.sales.rma.rules.update', ':id')}`.replace(':id', params.id);

                formData.append('_method', 'put');
            }

            this.$axios.post(url, formData, {
                    headers: {
                        'Content-Type': 'multipart/form-data'
                    }
                })
                .then((response) => {
                    this.$refs.rulesModal.close();

                    this.$emitter.emit('add-flash', {
                        type: 'success',
                        message: response.data.message
                    });

                    this.$refs.datagrid.get();

                    resetForm();
                })
                .catch(error => {
                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        editModal(url) {
            this.$axios.get(url)
                .then((response) => {
                    this.rules = response.data;

                    this.$refs.rulesModal.toggle();
                });
        },

        resetForm() {
            this.rules = {};
        },
    },
})
</script>

<template>
                <div>
                    <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <!-- Title -->
                        <p class="text-xl font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.sales.rma.rules.index.title') }}
    </p>

                        <template v-if="$can('sales.rma.rules.create')">
    <!-- Create Button -->
                            <div class="flex items-center gap-x-2.5">
                                <button
                                    class="primary-button"
                                    @click="selectedLocales=0; resetForm(); $refs.rulesModal.toggle()"
                                >
                                    {{ $t('admin::app.sales.rma.rules.index.create-btn') }}
    </button>
                            </div>
                        </template>
    </div>

                    <DataTable :src="$route('admin.sales.rma.rules.index')" ref="datagrid">

                        <!-- DataGrid Body -->
                        <template #body="{
                            isLoading,
                            available,
                            applied,
                            selectAll,
                            sort,
                            performAction
                        }">
                            <div
                                v-for="record in available.records"
                                class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                :style="'grid-template-columns: repeat(' + (record.actions.length ? 6 : 4) + ', 1fr);'"
                            >
                                <template v-if="$truthy((($truthy(($can('sales.rma.rules.edit'))) || $truthy(($can('sales.rma.rules.delete'))))))">
    <input
                                        type="checkbox"
                                        :name="`mass_action_select_record_${record.id}`"
                                        :id="`mass_action_select_record_${record.id}`"
                                        :value="record.id"
                                        class="peer hidden"
                                        v-model="applied.massActions.indices"
                                    >

                                    <label
                                        class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"
                                        :for="`mass_action_select_record_${record.id}`"
                                    >
                                    </label>
                                </template>
                                <!-- ID -->
                                <p v-text="record.id"></p>

                                <!-- Code -->
                                <p v-text="record.name"></p>

                                <!-- Name -->
                                <p v-html="record.status"></p>

                                <!-- Return Period -->
                                <p v-text="record.return_period"></p>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$truthy(($can('sales.rma.rules.edit')))">
    <a @click="selectedLocales=1; editModal(record.actions.find(action => action.method === 'GET').url)">
                                            <span
                                                :class="record.actions.find(action => action.title === 'Edit')?.icon"
                                                class="cursor-pointer rounded-md p-1 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                :title="record.actions.find(action => action.title === 'Edit')?.title"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$truthy(($can('sales.rma.rules.delete')))">
    <a @click="performAction(record.actions.find(action => action.method === 'DELETE'))">
                                            <span
                                                :class="record.actions.find(action => action.method === 'DELETE')?.icon"
                                                class="icon-delete cursor-pointer rounded-md p-2 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                :title="record.actions.find(action => action.method === 'DELETE')?.title"
                                            >
                                            </span>
                                        </a>
                                    </template>
    </div>
                            </div>
                        </template>
                    </DataTable>
                    <!-- Modal Component -->
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                        <form
                            @submit="handleSubmit($event, updateOrCreate)"
                            ref="createRulesForm"
                        >

                                <Dialog ref="rulesModal"><template #header>
                                        <p v-if="! selectedLocales" class="text-lg font-bold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.rma.rules.create.create-title') }}
    </p>

                                        <p v-else class="text-lg font-bold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.rma.rules.edit.edit-title') }}
    </p>
                                    </template><template #content>

                                        <FormControl type="hidden" name="id" v-model="rules.id" />
                                        <FormLabel class="font-semibold">
                                            {{ $t('admin::app.sales.rma.rules.create.rule-details') }}
    </FormLabel>
                                        <hr class="mb-2"/>

                                        <!-- Rules Title -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.sales.rma.rules.create.rules-title') }}
    </FormLabel>
                                            <FormControl type="text" name="name" rules="required" :value="$old('name')" v-model="rules.name" :label="$t('admin::app.sales.rma.rules.create.rules-title')" :placeholder="$t('admin::app.sales.rma.rules.create.rules-title')" />
                                            <FormError control-name="name" />
    </FormField>
                                        <!-- Status -->
                                        <FormField>
                                            <FormLabel>
                                                {{ $t('admin::app.sales.rma.reasons.create.status') }}
    </FormLabel>
                                            <input
                                                type="hidden"
                                                name="status"
                                                value="0"
                                            />

                                            <FormControl type="switch" name="status" value="1" :label="$t('admin::app.sales.rma.rules.create.status')" :checked="(rules.status == 1) ? 1 : 0" />
    </FormField>
                                        <!-- Rules Description -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.sales.rma.rules.create.rule-description') }}
    </FormLabel>
                                            <FormControl type="textarea" name="description" rules="required|min:1|max:70" :value="$old('description')" v-model="rules.description" :label="$t('admin::app.sales.rma.rules.create.rule-description')" :placeholder="$t('admin::app.sales.rma.rules.create.rule-description')" />
                                            <FormError control-name="description" />
    </FormField>
                                        <hr/>

                                        <!-- Resolutions Period -->
                                        <FormLabel class="font-semibold mt-4">
                                            {{ $t('admin::app.sales.rma.rules.create.resolutions-period') }}
    </FormLabel>
                                        <hr class="mb-2"/>

                                        <!-- Return Period -->
                                        <FormField>
                                            <FormLabel>
                                                {{ $t('admin::app.sales.rma.rules.index.datagrid.return-period') }}
    </FormLabel>
                                            <FormControl type="number" name="return_period" rules="min_value:1" :value="$old('return_period')" v-model="rules.return_period" :label="$t('admin::app.sales.rma.rules.index.datagrid.return-period')" :placeholder="$t('admin::app.sales.rma.rules.index.datagrid.return-period')" />
                                            <FormError control-name="return_period" />
    </FormField>

                                    </template><template #footer>
                                        <div class="flex items-center gap-x-2.5">
                                            <!-- Save Button -->
                                            <button
                                                type="submit"
                                                class="primary-button"
                                            >
                                                {{ $t('admin::app.sales.rma.rules.create.save-btn') }}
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
