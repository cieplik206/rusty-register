<!-- `v-subscribers`, ported from resources/views/admin/marketing/communications/subscribers/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VSubscribers',
    data() {
        return {
            selectedSubscriber: {},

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
        update(params, { resetForm, setErrors  }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.subscriberCreateForm);

            formData.append('_method', 'put');

            this.$axios.post(`${$route('admin.marketing.communications.subscribers.update')}`, formData)
            .then((response) => {
                this.isLoading = false;

                this.$refs.groupCreateModal.close();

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

        editModal(url) {
            this.$axios.get(url)
                .then((response) => {
                    this.selectedSubscriber = response.data.data;

                    this.$refs.groupCreateModal.toggle();
                })
                .catch(error => this.$emitter.emit('add-flash', {
                    type: 'error', message: error.response.data.message
                }));
        }
    }
})
</script>

<template>
                <div>
                    <DataTable :src="$route('admin.marketing.communications.subscribers.index')" ref="datagrid" :shimmer-columns="4">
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
                                <!-- Id -->
                                <p>{{ record.id }}</p>

                                <!-- Status -->
                                <p>{{ record.status }}</p>

                                <!-- Email -->
                                <p>{{ record.email }}</p>

                                    <!-- Actions -->
                                    <div class="flex justify-end">
                                        <template v-if="$can('marketing.communications.subscribers.edit')">
    <a @click="editModal(record.actions.find(action => action.index === 'edit')?.url)">
                                                <span
                                                    :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                    class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                >
                                                </span>
                                            </a>
                                        </template>
                                        <template v-if="$can('marketing.communications.subscribers.delete')">
    <a @click="performAction(record.actions.find(action => action.index === 'delete'))">
                                                <span
                                                    :class="record.actions.find(action => action.index === 'delete')?.icon"
                                                    class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                >
                                                </span>
                                            </a>
                                        </template>
    </div>
                                </div>
                            </template>
                        </template>
                    </DataTable>
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                        <form
                            @submit="handleSubmit($event, update)"
                            ref="subscriberCreateForm"
                        >
                            <!-- Create Group Modal -->
                            <Dialog ref="groupCreateModal"><template #header>
                                    <p class="text-lg font-bold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.marketing.communications.subscribers.index.edit.title') }}
    </p>
                                </template><template #content>
                                    <!-- ID -->
                                    <FormControl type="hidden" name="id" />
                                    <!-- Email -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.communications.subscribers.index.edit.email') }}
    </FormLabel>
                                        <FormControl type="hidden" name="id" v-model="selectedSubscriber.id" />
                                        <FormControl type="text" class="mb-1 cursor-not-allowed" name="email" rules="required" :value="$old('email')" v-model="selectedSubscriber.email" :label="$t('admin::app.marketing.communications.subscribers.index.edit.email')" :disabled="true" />
                                        <FormError control-name="email" />
    </FormField>
                                    <!-- Subscribed -->
                                    <FormField class="mb-0!">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.communications.subscribers.index.edit.subscribed') }}
    </FormLabel>

                                        <FormControl type="select" class="mb-1 cursor-pointer" name="is_subscribed" rules="required" v-model="selectedSubscriber.is_subscribed" :label="$t('admin::app.marketing.communications.subscribers.index.edit.subscribed')">
                                            <template v-for="(state, idx1) in $values(['true', 'false'])" :key="idx1">
    <option
                                                    :value="(state == 'true' ? 1 : 0)"
                                                >
                                                    {{ $t($cat('admin::app.marketing.communications.subscribers.index.edit.', state)) }}
    </option>
                                            </template>
    </FormControl>
                                        <FormError control-name="is_subscribed" />
    </FormField>
    </template><template #footer>
                                    <!-- Save Button -->
                                    <Button button-type="submit" class="primary-button" :title="$t('admin::app.marketing.communications.subscribers.index.edit.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                                <!-- Modal Header -->

                                <!-- Modal Content -->

                                <!-- Modal Footer -->

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
