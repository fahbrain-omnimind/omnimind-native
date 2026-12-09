// SPDX-License-Identifier: GPL-2.0
/*
 * omnimind_ternary.c — kernel-side ternary shim for the OmniMind Gêmeo.
 *
 * Materializa o tryte de 6 trits balanceados do ShadowVerdict no kernel:
 *   /proc/omnimind/ternary       (escrita)  decimal [-364,364] ou 6 trits
 *   /proc/omnimind/ternary_state (leitura)  JSON com valor, seq e writes
 *   /dev/omnimind_ternary        (RW)       mesmo protocolo dos proc files
 *
 * Contrato de escrita:
 *   "123\n"            → valor decimal, convertido para 6 trits balanceados
 *   "1 0 1 1 0 1\n"    → trits explícitos, LSB primeiro, cada um -1/0/+1
 *
 * Contrato de leitura (JSON, uma linha):
 *   {"tryte_6_value":123,"seq":4,"writes":4,
 *    "trits":[1,0,1,1,0,1],"schema":"omnimind_ternary_v1"}
 *
 * `seq` e `writes` são contadores monotônicos incrementados a cada escrita
 * válida — provam que o valor chegou ao registrado do kernel. O桥 Rust
 * (crates/omnimind-shadow/src/kernel_ternary.rs) compara o readback.
 *
 * Segurança: parsing limitado a 255 bytes, validação de faixa, mutex único,
 * nenhum ioctl, nenhum acesso a MSR/PMC. Módulo isolado; pode ser carregado
 * num guest QEMU com headers do mesmo kernel (ver docs/QEMU_TERNARY_LAB.md).
 */

#include <linux/fs.h>
#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/miscdevice.h>
#include <linux/module.h>
#include <linux/mutex.h>
#include <linux/proc_fs.h>
#include <linux/seq_file.h>
#include <linux/slab.h>
#include <linux/string.h>
#include <linux/uaccess.h>

#define PROC_DIR "omnimind"
#define TRIT_LEN 6
#define VALUE_MIN (-364)
#define VALUE_MAX 364
#define PAYLOAD_MAX 256

#define DRV_VERSION "1.1.0"

MODULE_LICENSE("GPL");
MODULE_AUTHOR("fahbrain-omnimind");
MODULE_DESCRIPTION("OmniMind ternary procfs/dev shim (6-trit readback bridge)");
MODULE_VERSION(DRV_VERSION);

static int ternary_trits[TRIT_LEN];
static unsigned long long ternary_seq;
static unsigned long long ternary_writes;
static DEFINE_MUTEX(ternary_lock);

static struct proc_dir_entry *omnimind_dir;
static struct proc_dir_entry *ternary_entry;
static struct proc_dir_entry *ternary_state_entry;

/* Converte 6 trits (LSB first) para o inteiro balanceado. */
static int trits_to_value(const int t[TRIT_LEN])
{
	int value = 0;
	int weight = 1;
	int i;

	for (i = 0; i < TRIT_LEN; i++) {
		value += t[i] * weight;
		weight *= 3;
	}
	return value;
}

/* Converte um inteiro em 6 trits balanceados {-1,0,+1}, LSB first. */
static void value_to_trits(int value, int out[TRIT_LEN])
{
	int i;

	for (i = 0; i < TRIT_LEN; i++) {
		int rem = value % 3;
		int quot = value / 3;

		/* C %/ truncate toward zero; normalize to {-1,0,1}. */
		if (rem == 2) {
			rem = -1;
			quot += 1;
		} else if (rem == -2) {
			rem = 1;
			quot -= 1;
		}
		/* rem == -1 stays -1 (balanced ternary), no adjustment. */
		out[i] = rem;
		value = quot;
	}
}

/* Parseia o payload recebido (decimal ou seis trits) sem confiar no usuário. */
static int parse_payload(const char __user *buf, size_t count, int out[TRIT_LEN])
{
	char kbuf[PAYLOAD_MAX];
	size_t n = min_t(size_t, count, sizeof(kbuf) - 1);
	int parsed[TRIT_LEN];
	int pos = 0;
	long value;
	char *cursor;
	char *end;

	if (copy_from_user(kbuf, buf, n))
		return -EFAULT;
	kbuf[n] = '\0';

	while (n > 0 && (kbuf[n - 1] == '\n' || kbuf[n - 1] == '\r' ||
			 kbuf[n - 1] == ' ' || kbuf[n - 1] == '\t'))
		kbuf[--n] = '\0';
	if (n == 0)
		return -EINVAL;

	/* Modo trits: qualquer espaço/tab separa os seis dígitos. */
	if (strpbrk(kbuf, " \t")) {
		cursor = kbuf;
		while (*cursor && pos < TRIT_LEN) {
			while (*cursor == ' ' || *cursor == '\t')
				cursor++;
			if (!*cursor)
				break;
			end = cursor;
			while (*end && *end != ' ' && *end != '\t')
				end++;
			if (*end)
				*end++ = '\0';
			if (kstrtol(cursor, 10, &value))
				return -EINVAL;
			if (value < -1 || value > 1)
				return -EINVAL;
			parsed[pos++] = (int)value;
			cursor = end;
		}
		if (pos != TRIT_LEN)
			return -EINVAL;
		memcpy(out, parsed, sizeof(parsed));
		return 0;
	}

	/* Modo decimal padrão. */
	if (kstrtol(kbuf, 10, &value))
		return -EINVAL;
	if (value < VALUE_MIN || value > VALUE_MAX)
		return -ERANGE;
	value_to_trits((int)value, out);
	return 0;
}

static ssize_t ternary_write(struct file *file, const char __user *buf,
			     size_t count, loff_t *ppos)
{
	int parsed[TRIT_LEN];
	int ret = parse_payload(buf, count, parsed);

	if (ret)
		return ret;
	mutex_lock(&ternary_lock);
	memcpy(ternary_trits, parsed, sizeof(parsed));
	ternary_seq++;
	ternary_writes++;
	mutex_unlock(&ternary_lock);
	return count;
}

static int format_state(char *dst, size_t len)
{
	int t[TRIT_LEN];

	mutex_lock(&ternary_lock);
	memcpy(t, ternary_trits, sizeof(t));
	snprintf(dst, len,
		 "{\"tryte_6_value\":%d,\"seq\":%llu,\"writes\":%llu,"
		 "\"trits\":[%d,%d,%d,%d,%d,%d],\"schema\":\"omnimind_ternary_v1\"}\n",
		 trits_to_value(t), ternary_seq, ternary_writes,
		 t[0], t[1], t[2], t[3], t[4], t[5]);
	mutex_unlock(&ternary_lock);
	return strlen(dst);
}

static int ternary_state_show(struct seq_file *m, void *v)
{
	char line[PAYLOAD_MAX];

	format_state(line, sizeof(line));
	seq_puts(m, line);
	return 0;
}

static int ternary_state_open(struct inode *inode, struct file *file)
{
	return single_open(file, ternary_state_show, NULL);
}

static const struct proc_ops ternary_write_proc_ops = {
	.proc_write = ternary_write,
	.proc_lseek = noop_llseek,
};

static const struct proc_ops ternary_state_proc_ops = {
	.proc_open = ternary_state_open,
	.proc_read = seq_read,
	.proc_lseek = seq_lseek,
	.proc_release = single_release,
};

static int ternary_dev_open(struct inode *inode, struct file *file)
{
	return 0;
}

static int ternary_dev_release(struct inode *inode, struct file *file)
{
	return 0;
}

static ssize_t ternary_dev_read(struct file *file, char __user *buf,
				size_t count, loff_t *ppos)
{
	char line[PAYLOAD_MAX];
	int len = format_state(line, sizeof(line));

	return simple_read_from_buffer(buf, count, ppos, line, len);
}

static const struct file_operations ternary_dev_fops = {
	.owner = THIS_MODULE,
	.open = ternary_dev_open,
	.read = ternary_dev_read,
	.write = ternary_write,
	.release = ternary_dev_release,
};

static struct miscdevice ternary_misc = {
	.minor = MISC_DYNAMIC_MINOR,
	.name = "omnimind_ternary",
	.mode = 0666,
	.fops = &ternary_dev_fops,
};

static int __init omnimind_ternary_init(void)
{
	int ret;

	omnimind_dir = proc_mkdir(PROC_DIR, NULL);
	if (!omnimind_dir)
		return -ENOMEM;

	ternary_entry = proc_create("ternary", 0666, omnimind_dir,
				    &ternary_write_proc_ops);
	if (!ternary_entry) {
		ret = -ENOMEM;
		goto err_dir;
	}
	ternary_state_entry = proc_create("ternary_state", 0444, omnimind_dir,
					 &ternary_state_proc_ops);
	if (!ternary_state_entry) {
		ret = -ENOMEM;
		goto err_ternary;
	}
	ret = misc_register(&ternary_misc);
	if (ret)
		goto err_state;

	pr_info("omnimind_ternary: /proc/omnimind/{ternary,ternary_state} + /dev/omnimind_ternary prontos (v%s)\n",
		DRV_VERSION);
	return 0;

err_state:
	proc_remove(ternary_state_entry);
err_ternary:
	proc_remove(ternary_entry);
err_dir:
	proc_remove(omnimind_dir);
	return ret;
}

static void __exit omnimind_ternary_exit(void)
{
	misc_deregister(&ternary_misc);
	proc_remove(ternary_state_entry);
	proc_remove(ternary_entry);
	proc_remove(omnimind_dir);
	pr_info("omnimind_ternary: descarregado\n");
}

module_init(omnimind_ternary_init);
module_exit(omnimind_ternary_exit);
