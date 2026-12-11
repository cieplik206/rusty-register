<!-- `v-create-sitemaps`, ported from resources/views/admin/marketing/search-seo/sitemaps/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateSitemaps',
    data() {
        return {
            sitemap: {
                channels: [],
            },

            selectedSitemap: 0,

            isLoading: false,
        }
    },

    computed: {
        gridsCount() {
            let count = this.$refs.datagrid.available.columns.filter((column) => column.visibility).length;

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
        updateOrCreate(params, { resetForm, setErrors }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.sitemapCreateForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.marketing.search_seo.sitemaps.update')}` : `${$route('admin.marketing.search_seo.sitemaps.store')}`, formData)
                .then((response) => {
                    this.isLoading = false;

                    this.$refs.sitemapUpdateOrCreateModal.close();

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$refs.datagrid.get();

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
                    this.sitemap = {
                        ...response.data.data,
                        channels: (response.data.data.channels ?? []).map(String),
                    };

                    this.$refs.sitemapUpdateOrCreateModal.toggle();
                })
                .catch(error => {
                    console.log(error);
                });
        },

        resetForm() {
            this.sitemap = {
                channels: [],
            };
        },
    },
})
</script>

<template>
                <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                    <p class="text-xl font-bold text-gray-800 dark:text-white">
                        {{ $t('admin::app.marketing.search-seo.sitemaps.index.title') }}
    </p>

                    <!-- Create Button -->
                    <template v-if="$can('marketing.search_seo.sitemaps.create')">
    <div
                            class="primary-button"
                            @click="selectedSitemap=0; resetForm(); $refs.sitemapUpdateOrCreateModal.toggle()"
                        >
                            {{ $t('admin::app.marketing.search-seo.sitemaps.index.create-btn') }}
    </div>
                    </template>
    </div>

                <DataTable :src="$route('admin.marketing.search_seo.sitemaps.index')" ref="datagrid">
                    <template #body="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.body" />
    </template>

                        <template v-else>
                            <div
                                v-for="record in available.records"
                                class="row grid items-center gap-2.5 break-all border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                :style="`grid-template-columns: repeat(${gridsCount}, minmax(0, 1fr))`"
                            >
                                <!-- ID -->
                                <p>{{ record.id }}</p>

                                <!-- Channel -->
                                <p>{{ record.channel }}</p>

                                <!-- File Name -->
                                <p>{{ record.file_name }}</p>

                                <!-- Path -->
                                <p>{{ record.path }}</p>

                                <!-- URL -->
                                <div class="flex flex-col gap-1">
                                    <a
                                        v-for="url in (Array.isArray(record.url) ? record.url : [record.url])"
                                        :key="url"
                                        :href="url"
                                        target="_blank"
                                        class="text-blue-600 hover:underline dark:text-blue-300"
                                    >
                                        {{ url }}
                                    </a>
                                </div>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$can('marketing.search_seo.sitemaps.edit')">
    <a @click="selectedSitemap=1; editModal(record.actions.find(action => action.index === 'edit')?.url)">
                                            <span
                                                :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$can('marketing.search_seo.sitemaps.delete')">
    <a @click="performAction(record.actions.find(action => action.index === 'delete'))">
                                            <span
                                                :class="record.actions.find(action => action.index === 'delete')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
    </div>
                            </div>
                        </template>
                    </template>
                </DataTable>

                <!-- Model Form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                    <!-- Create Sitemap form -->
                    <form
                        @submit="handleSubmit($event, updateOrCreate)"
                        ref="sitemapCreateForm"
                    >
                        <Dialog ref="sitemapUpdateOrCreateModal"><template #header>
                                <!-- Edit Modal title -->
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-if="selectedSitemap"
                                >
                                    {{ $t('admin::app.marketing.search-seo.sitemaps.index.edit.title') }}
    </p>

                                <!-- Create Modal title -->
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-else
                                >
                                    {{ $t('admin::app.marketing.search-seo.sitemaps.index.create.title') }}
    </p>
                            </template><template #content>
                                <!-- ID -->
                                <FormControl type="hidden" name="id" v-model="sitemap.id" />
                                <!-- File Name -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.sitemaps.index.create.file-name') }}
    </FormLabel>
                                    <FormControl type="text" name="file_name" rules="required" v-model="sitemap.file_name" :label="$t('admin::app.marketing.search-seo.sitemaps.index.create.file-name')" :placeholder="$t('admin::app.marketing.search-seo.sitemaps.index.create.file-name')" />
                                    <FormError control-name="file_name" />
                                    <p class="mt-2 text-xs font-medium text-gray-600 ltr:ml-1 rtl:mr-1 dark:text-gray-300">
                                        {{ $t('admin::app.marketing.search-seo.sitemaps.index.create.file-name-info') }}
    </p>

                                </FormField>
                                <!-- File Path -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.search-seo.sitemaps.index.create.path') }}
    </FormLabel>
                                    <FormControl type="text" name="path" rules="required" v-model="sitemap.path" :label="$t('admin::app.marketing.search-seo.sitemaps.index.create.path')" :placeholder="$t('admin::app.marketing.search-seo.sitemaps.index.create.path')" />
                                    <FormError control-name="path" />
                                    <p class="mt-2 text-xs font-medium text-gray-600 ltr:ml-1 rtl:mr-1 dark:text-gray-300">
                                        {{ $t('admin::app.marketing.search-seo.sitemaps.index.create.path-info') }}
    </p>
                                </FormField>
                                <!-- Select Channels -->
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.search-seo.sitemaps.index.create.channels') }}
    </FormLabel>
                                <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <FormField class="mb-2! flex select-none items-center gap-2.5 last:mb-0!">
                                        <FormControl type="checkbox" :id="$cat('channels_', channel?.id)" name="channels[]" rules="required" :value="$str(channel?.id)" v-model="sitemap.channels" :for="$cat('channels_', channel?.id)" :label="$t('admin::app.marketing.search-seo.sitemaps.index.create.channels')" />
                                        <label
                                            class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                            :for="`channels_${channel?.id}`"

                                        >
                                            {{ $core.getChannelName(channel) }}
                                        </label>
                                    </FormField>
    </template>
                                <FormError control-name="channels[]" />
    </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="submit" class="primary-button" :title="$t('admin::app.marketing.search-seo.sitemaps.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
