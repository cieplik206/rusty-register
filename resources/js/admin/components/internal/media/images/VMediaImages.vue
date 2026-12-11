<!-- `v-media-images`, ported from resources/views/admin/components/media/images.html -->
<script>
import { defineComponent } from 'vue'
import { $aiModelsForProviders, $asset, $core, $route, $select, $split, $t, $truthy } from '@admin/runtime'
import VMediaImageItem from './VMediaImageItem.vue'

export default defineComponent({
    name: 'VMediaImages',
    components: { VMediaImageItem },

    props: {
        name: {
            type: String,
            default: 'images',
        },

        acceptedTypes: {
            type: String,
            default: 'image/*',
        },

        maxSize: {
            type: [Number, String],
            default: 0,
        },

        allowMultiple: {
            type: Boolean,
            default: false,
        },

        showPlaceholders: {
            type: Boolean,
            default: false,
        },

        uploadedImages: {
            type: Array,
            default: () => []
        },

        width: {
            type: String,
            default: '120px'
        },

        height: {
            type: String,
            default: '120px'
        },

        enableSeo: {
            type: Boolean,
            default: false,
        },

        metaName: {
            type: String,
            default: '',
        },

        errors: {
            type: Object,
            default: () => ({})
        },

        setFieldError: {
            type: Function,
        },
    },

    data() {
        return {
            images: [],

            newImageIndex: 0,

            clientError: '',

            placeholders: [
                {
                    label: `${$t('admin::app.components.media.images.placeholders.front')}`,
                    image: `${$asset('images/product-placeholders/front.svg')}`
                }, {
                    label: `${$t('admin::app.components.media.images.placeholders.next')}`,
                    image: `${$asset('images/product-placeholders/next-1.svg')}`
                }, {
                    label: `${$t('admin::app.components.media.images.placeholders.next')}`,
                    image: `${$asset('images/product-placeholders/next-2.svg')}`
                }, {
                    label: `${$t('admin::app.components.media.images.placeholders.zoom')}`,
                    image: `${$asset('images/product-placeholders/zoom.svg')}`
                }, {
                    label: `${$t('admin::app.components.media.images.placeholders.use-cases')}`,
                    image: `${$asset('images/product-placeholders/use-cases.svg')}`
                }, {
                    label: `${$t('admin::app.components.media.images.placeholders.size')}`,
                    image: `${$asset('images/product-placeholders/size.svg')}`
                }
            ],

            isLoading: false,

            ai: {
                enabled: Boolean(`${($truthy($core.getConfigData('magic_ai.general.settings.enabled')) && $truthy($core.getConfigData('magic_ai.admin_features.image_generation.enabled')))}`),

                models: (($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))),

                model: `${(((((((($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image')) !== undefined) && !(($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image')) == null)) && (($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0] !== undefined)) && !(($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0] == null)) && (($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0]?.['value'] !== undefined)) && !(($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0]?.['value'] == null) ? ($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0]?.['value'] : ''))}`,

                prompt: null,

                n: 1,

                size: '1:1',

                quality: 'medium',

                images: [],
            },
        }
    },

    computed: {
        /**
         * The generated images the admin has selected.
         */
        selectedAIImages() {
            return this.ai.images.filter(image => image.selected);
        },

        /**
         * The keys of the form's errors that belong to one of this field's files.
         */
        errorKeys() {
            const toPath = key => key.replace(/\[\]$/, '').replace(/\[(.*?)\]/g, '.$1');

            const field = toPath(this.name) + '.';

            return Object.keys(this.errors).filter(key => toPath(key).startsWith(field));
        },

        /**
         * The first error the form holds for one of this field's files.
         */
        errorMessage() {
            return this.errors[this.errorKeys[0]];
        },

        /**
         * The error shown under the field, the server's for one of its files before the one found on picking.
         */
        fieldError() {
            return this.errorMessage ?? this.clientError;
        },

        /**
         * The extensions the field accepts, written for display from its accepted types.
         */
        acceptedExtensions() {
            const subtypeExtensions = {
                'svg+xml': 'svg',
                'quicktime': 'mov',
                'x-icon': 'ico',
                'vnd.microsoft.icon': 'ico',
            };

            const types = (this.acceptedTypes || '')
                .split(',')
                .map(type => type.trim().toLowerCase())
                .filter(Boolean);

            const extensions = types
                .filter(type => ! type.endsWith('*'))
                .map(type => {
                    if (! type.includes('/')) {
                        return type.replace(/^\.?/, '.');
                    }

                    const subtype = type.split('/').pop();

                    return '.' + (subtypeExtensions[subtype] ?? subtype);
                });

            const labels = extensions.length
                ? extensions
                : types.map(type => type.split('/').shift()).filter(type => type !== '*');

            return [...new Set(labels)].join(', ');
        },
    },

    watch: {
        fieldError(message) {
            if (message) {
                this.focusError();
            }
        },
    },

    mounted() {
        this.images = this.uploadedImages;

        if (this.fieldError) {
            this.focusError('instant');
        }
    },

    beforeUnmount() {
        this.clearErrors();
    },

    methods: {
        /**
         * Add the picked files to the field, provided each is of a type and size it accepts.
         */
        add() {
            let imageInput = this.$refs[this.$.uid + '_imageInput'];

            if (imageInput.files == undefined) {
                return;
            }

            this.clearErrors();

            const refusal = this.refusalFor(imageInput.files);

            if (refusal) {
                this.clientError = refusal;

                return;
            }

            imageInput.files.forEach((file, index) => {
                this.images.push(this.newImage(file, file.name.replace(/\.[^/.]+$/, '')));
            });
        },

        /**
         * Why the files cannot be added to the field, or an empty string when they can.
         */
        refusalFor(files) {
            if (! Array.from(files).every(file => this.isAcceptedType(file))) {
                return `${$t('admin::app.components.media.images.not-allowed-error')}`.replace(':types', this.acceptedExtensions);
            }

            if (Array.from(files).some(file => this.exceedsMaxSize(file))) {
                return `${$t('admin::app.components.media.images.size-limit-error')}`.replace(':size', this.formattedSizeLimit());
            }

            return '';
        },

        /**
         * Whether the field accepts the file, by its extension or its MIME type.
         */
        isAcceptedType(file) {
            const types = (this.acceptedTypes || '')
                .split(',')
                .map(type => type.trim().toLowerCase())
                .filter(Boolean);

            if (
                ! types.length
                || types.includes('*')
                || types.includes('*/*')
            ) {
                return true;
            }

            const mime = (file.type || '').toLowerCase();

            const extension = (file.name || '').split('.').pop().toLowerCase();

            return types.some(type => {
                if (type.endsWith('/*')) {
                    return mime.startsWith(type.slice(0, -1));
                }

                if (type.includes('/')) {
                    return mime === type;
                }

                return (type.startsWith('.') ? type.slice(1) : type) === extension;
            });
        },

        /**
         * Whether the file is larger than the field, or PHP, accepts.
         */
        exceedsMaxSize(file) {
            const limit = this.sizeLimitKilobytes();

            return limit > 0
                && file.size > limit * 1024;
        },

        /**
         * The largest file the field takes in kilobytes, the lower of its own limit and PHP's.
         */
        sizeLimitKilobytes() {
            const limits = [($core.getMaxUploadSize()), Number(this.maxSize) || 0].filter(limit => limit > 0);

            return limits.length ? Math.min(...limits) : 0;
        },

        /**
         * The size limit written for the admin, in megabytes from one megabyte up.
         */
        formattedSizeLimit() {
            const kilobytes = this.sizeLimitKilobytes();

            return kilobytes >= 1024
                ? (Math.round((kilobytes / 1024) * 10) / 10) + ' MB'
                : kilobytes + ' KB';
        },

        /**
         * Build the entry of a newly added image.
         */
        newImage(file, fileName) {
            return {
                id: 'image_' + this.newImageIndex++,
                url: '',
                alt_text: '',
                file_name: fileName,
                file: file,
            };
        },

        /**
         * Remove an image from the field.
         */
        remove(image) {
            let index = this.images.indexOf(image);

            this.images.splice(index, 1);

            this.clearErrors();
        },

        /**
         * Forget the errors of this field's files, which the form otherwise keeps until the page reloads.
         */
        clearErrors() {
            this.clientError = '';

            this.errorKeys.forEach(key => this.setFieldError?.(key, undefined));
        },

        /**
         * Show, under the field, why a file picked to replace an existing image was refused.
         */
        setClientError(message) {
            this.clearErrors();

            this.clientError = message;
        },

        /**
         * Bring this field's error into view when no field before it holds one. On load it jumps rather
         * than glides, so scroll anchoring keeps it there while the editors above it finish growing.
         */
        focusError(behavior = 'smooth') {
            this.$nextTick(() => {
                const errorElement = this.$el?.querySelector?.('[data-field-error]');

                if (! errorElement) {
                    return;
                }

                if (document.querySelector('[data-field-error]') !== errorElement) {
                    return;
                }

                errorElement.scrollIntoView({
                    behavior,
                    block: 'center',
                });
            });
        },

        /**
         * Generate images from the prompt of the AI modal.
         */
        generate(params, { setErrors }) {
            this.isLoading = true;

            let self = this;

            this.$axios.post(`${$route('admin.magic_ai.image')}`, params)
                .then(response => {
                    this.isLoading = false;

                    self.ai.images = response.data.images;
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    } else {
                        this.$emitter.emit('add-flash', { type: 'error', message: error.response.data.message });
                    }
                });
        },

        /**
         * Add the selected generated images to the field.
         */
        apply() {
            this.selectedAIImages.forEach((image, index) => {
                this.images.push(this.newImage(this.getBase64ToFile(image.url, 'temp.png'), ''));
            });

            this.$refs.magicAIImageModal.close();
        },

        /**
         * Convert a base64 image into a file.
         */
        getBase64ToFile(base64, filename) {
            var arr = base64.split(','),
                mime = arr[0].match(/:(.*?);/)[1],
                bstr = atob(arr[arr.length - 1]), 
                n = bstr.length, 
                u8arr = new Uint8Array(n);

            while (n--) {
                u8arr[n] = bstr.charCodeAt(n);
            }

            return new File([u8arr], filename, {type:mime});
        },

        /**
         * Reset the AI modal to its defaults.
         */
        resetAIModal() {
            this.ai = {
                enabled: Boolean(`${($truthy($core.getConfigData('magic_ai.general.settings.enabled')) && $truthy($core.getConfigData('magic_ai.admin_features.image_generation.enabled')))}`),

                models: (($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))),

                model: `${(((((((($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image')) !== undefined) && !(($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image')) == null)) && (($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0] !== undefined)) && !(($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0] == null)) && (($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0]?.['value'] !== undefined)) && !(($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0]?.['value'] == null) ? ($aiModelsForProviders(($select($split(($core.getConfigData('magic_ai.admin_features.image_generation.providers') ?? ''), ','))), 'image'))?.[0]?.['value'] : ''))}`,

                prompt: null,

                n: 1,

                size: '1:1',

                quality: 'medium',

                images: [],
            };
        }
    }
})
</script>

<template>
            <!-- Panel Content -->
            <div class="grid">
                <div class="flex flex-wrap gap-1">
                    <!-- Upload Image Button -->
                    <template v-if="allowMultiple || images.length == 0">
                        <!-- AI Image Generation Button -->
                        <label
                            class="grid h-30 max-h-30 min-h-27.5 w-full min-w-27.5 max-w-30 cursor-pointer items-center justify-items-center rounded-sm border border-dashed border-blue-300 transition-all hover:border-blue-600 dark:mix-blend-exclusion dark:invert"
                            :style="{'max-width': this.width, 'max-height': this.height}"
                            v-if="ai.enabled"
                            @click="resetAIModal(); $refs.magicAIImageModal.open()"
                        >
                            <div class="flex flex-col items-center">
                                <span class="icon-magic text-2xl text-blue-600"></span>

                                <p class="grid text-center text-sm font-semibold text-blue-600">
                                    {{ $t('admin::app.components.media.images.ai-add-image-btn') }}
                                    <span class="text-xs">
                                        {{ $t('admin::app.components.media.images.ai-btn-info') }}
    </span>
                                </p>
                            </div>
                        </label>

                        <!-- Upload Image Button -->
                        <label
                            class="grid h-30 max-h-30 min-h-27.5 w-full min-w-27.5 max-w-30 cursor-pointer items-center justify-items-center rounded-sm border border-dashed border-gray-300 transition-all hover:border-gray-400 dark:border-gray-800 dark:mix-blend-exclusion dark:invert"
                            :class="[fieldError ? 'border border-red-500' : 'border-gray-300']"
                            :style="{'max-width': this.width, 'max-height': this.height}"
                            :for="$.uid + '_imageInput'"
                        >
                            <div class="flex flex-col items-center">
                                <span class="icon-image text-2xl"></span>

                                <p class="grid text-center text-sm font-semibold text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.components.media.images.add-image-btn') }}
                                    <span class="text-xs">
                                        {{ $t('admin::app.components.media.images.allowed-types') }}
    </span>
                                </p>

                                <input
                                    type="file"
                                    class="hidden"
                                    :id="$.uid + '_imageInput'"
                                    :accept="acceptedTypes"
                                    :multiple="allowMultiple"
                                    :ref="$.uid + '_imageInput'"
                                    @change="add"
                                />
                            </div>
                        </label>
                    </template>

                    <!-- Uploaded Images -->
                    <draggable
                        class="flex flex-wrap gap-1"
                        ghost-class="draggable-ghost"
                        v-bind="{animation: 200}"
                        :list="images"
                        item-key="id"
                    >
                        <template #item="{ element, index }">
                            <v-media-image-item
                                :name="name"
                                :index="index"
                                :image="element"
                                :width="width"
                                :height="height"
                                :enable-seo="enableSeo"
                                :meta-name="metaName"
                                :accepted-types="acceptedTypes"
                                :refusal-for="refusalFor"
                                @onRemove="remove($event)"
                                @onChange="clearErrors"
                                @onRefusal="setClientError"
                             />
                        </template>
                    </draggable>

                    <!-- Placeholders -->
                    <template v-if="showPlaceholders && ! images.length">
                        <!-- Front Placeholder -->
                        <div
                            class="relative h-30 max-h-30 w-full min-w-30 max-w-30 rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert"
                            v-for="placeholder in placeholders"
                        >
                            <img :src="placeholder.image">

                            <p class="absolute bottom-4 w-full text-center text-xs font-semibold text-gray-400">
                                {{ placeholder.label }}
                            </p>
                        </div>
                    </template>

                    <!-- Use Teleport to move the modal to the body. -->
                    <Teleport to="body">
                        <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                            <form @submit="handleSubmit($event, generate)">
                                <!-- AI Content Generation Modal -->
                                <Dialog ref="magicAIImageModal" class="*:z-90"><template #header>
                                        <template v-if="! ai.images.length">
                                            <p class="flex items-center gap-2.5 text-lg font-bold text-gray-800 dark:text-white">
                                                <span class="icon-magic text-2xl text-gray-800"></span>

                                                {{ $t('admin::app.components.media.images.ai-generation.title') }}
    </p>
                                        </template>

                                        <template v-else>
                                            <p class="truncate text-lg font-bold text-gray-800 dark:text-white">
                                                <span
                                                    class="icon-arrow-right mr-1 cursor-pointer align-middle text-2xl hover:rounded-md hover:bg-gray-100 dark:hover:bg-gray-950"
                                                    @click="ai.images = []"
                                                ></span>

                                                <span class="align-middle">
                                                    {{ ai.prompt }}
                                                </span>
                                            </p>
                                        </template>
                                    </template><template #content>
                                        <div v-show="! ai.images.length">
                                            <!-- Prompt -->
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.components.media.images.ai-generation.prompt') }}
    </FormLabel>
                                                <FormControl type="textarea" name="prompt" rules="required" v-model="ai.prompt" :label="$t('admin::app.components.media.images.ai-generation.prompt')" />
                                                <FormError control-name="prompt" />
    </FormField>
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.components.media.images.ai-generation.number-of-images') }}
    </FormLabel>
                                                <FormControl type="text" name="n" rules="required" v-model="ai.n" :label="$t('admin::app.components.media.images.ai-generation.number-of-images')" />
                                                <FormError control-name="n" />
    </FormField>
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.components.media.images.ai-generation.size') }}
    </FormLabel>
                                                <FormControl type="select" name="size" rules="required" v-model="ai.size" :label="$t('admin::app.components.media.images.ai-generation.size')">
                                                    <option value="1:1">
                                                        {{ $t('admin::app.components.media.images.ai-generation.square') }}
    </option>

                                                    <option value="2:3">
                                                        {{ $t('admin::app.components.media.images.ai-generation.portrait') }}
    </option>

                                                    <option value="3:2">
                                                        {{ $t('admin::app.components.media.images.ai-generation.landscape') }}
    </option>
                                                </FormControl>
                                                <FormError control-name="size" />
    </FormField>
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.components.media.images.ai-generation.quality') }}
    </FormLabel>
                                                <FormControl type="select" name="quality" rules="required" v-model="ai.quality" :label="$t('admin::app.components.media.images.ai-generation.quality')">
                                                    <option value="high">
                                                        {{ $t('admin::app.components.media.images.ai-generation.high') }}
    </option>

                                                    <option value="medium">
                                                        {{ $t('admin::app.components.media.images.ai-generation.medium') }}
    </option>

                                                    <option value="low">
                                                        {{ $t('admin::app.components.media.images.ai-generation.low') }}
    </option>
                                                </FormControl>
                                                <FormError control-name="quality" />
    </FormField>
                                            <!-- Model Select -->
                                            <FormField v-if="ai.models && ai.models.length">
                                                <FormLabel>
                                                    {{ $t('admin::app.components.media.images.ai-generation.model') }}
    </FormLabel>
                                                <FormControl type="select" name="model" v-model="ai.model" :label="$t('admin::app.components.media.images.ai-generation.model')">
                                                    <option
                                                        v-for="option in ai.models"
                                                        :key="option.value"
                                                        :value="option.value"
                                                        v-text="option.title"
                                                    ></option>
                                                </FormControl>
                                                <FormError control-name="model" />
    </FormField>
    </div>

                                        <div v-show="ai.images.length">
                                            <div class="grid grid-cols-4 gap-5">
                                                <div
                                                    class="relative grid max-h-30 min-w-30 cursor-pointer justify-items-center overflow-hidden rounded-sm border-3 border-transparent transition-all hover:opacity-80"
                                                    :class="{'border-blue-600!': image.selected}"
                                                    v-for="image in ai.images"
                                                    @click="image.selected = ! image.selected"
                                                >
                                                    <!-- Image Preview -->
                                                    <img
                                                        class="h-30 w-30"
                                                        :src="image.url"
                                                    />
                                                </div>
                                            </div>
                                        </div>
                                    </template><template #footer>
                                        <div class="flex items-center gap-x-2.5">
                                            <template v-if="! ai.images.length">
                                                <button class="secondary-button">
                                                    <!-- Spinner -->
                                                    <template v-if="isLoading">
                                                        <img
                                                            class="h-5 w-5 animate-spin"
                                                            :src="$asset('images/spinner.svg')"
                                                        />

                                                        {{ $t('admin::app.components.media.images.ai-generation.generating') }}
    </template>

                                                    <template v-else>
                                                        <span class="icon-magic text-blue-600"></span>

                                                        {{ $t('admin::app.components.media.images.ai-generation.generate') }}
    </template>
                                                </button>
                                            </template>

                                            <template v-else>
                                                <button class="secondary-button">
                                                    <!-- Spinner -->
                                                    <template v-if="isLoading">
                                                        <img
                                                            class="h-5 w-5 animate-spin"
                                                            :src="$asset('images/spinner.svg')"
                                                        />

                                                        {{ $t('admin::app.components.media.images.ai-generation.regenerating') }}
    </template>

                                                    <template v-else>
                                                        <span class="icon-magic text-2xl text-blue-600"></span>

                                                        {{ $t('admin::app.components.media.images.ai-generation.regenerate') }}
    </template>
                                                </button>

                                                <Button button-type="button" class="primary-button" :title="$t('admin::app.components.media.images.ai-generation.apply')" :disabled="! selectedAIImages.length" @click="apply" />
    </template>
                                        </div>
                                    </template>
                                    <!-- Modal Header -->

                                    <!-- Modal Content -->

                                    <!-- Modal Footer -->

                                </Dialog>
    </form>
                        </AdminForm>
    </Teleport>
                </div>

                <p
                    class="mt-1 text-xs italic text-red-600"
                    data-field-error
                    v-if="fieldError"
                    v-text="fieldError"
                >
                </p>
            </div>
</template>
